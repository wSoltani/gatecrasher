//! Looks Workshop items up on GGNetwork and reads what their Workshop pages say they need.
//! The download itself happens in the user's browser.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::game::STEAM_APP_ID;

const REQUEST_URL: &str = "https://api.ggntw.com/steam.request";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub workshop_id: u64,
    pub name: String,
    pub size: String,
    pub image: Option<String>,
    /// The page to open in the browser; missing while GGNetwork is still preparing the file.
    pub url: Option<String>,
    pub queue_position: Option<u64>,
}

/// Another Workshop item that an item's page lists under "Required items".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Needed {
    pub workshop_id: u64,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum Problem {
    #[error("no Workshop item with this ID")]
    NotFound,
    #[error("this Workshop item is not an XCOM 2 mod")]
    OtherGame,
    #[error("GGNetwork's daily limit is reached")]
    DailyLimit,
    #[error("GGNetwork needs an account for this item")]
    NeedsAccount,
    #[error("this Workshop item is too big for GGNetwork")]
    TooBig,
    #[error("GGNetwork does not offer this Workshop item")]
    Refused,
    #[error("GGNetwork does not offer items with adult content")]
    AdultContent,
    #[error("GGNetwork offers this Workshop item to paying members only")]
    MembersOnly,
    #[error("GGNetwork is not responding")]
    NotResponding,
}

pub fn page_url(workshop_id: u64) -> String {
    format!("https://steamcommunity.com/sharedfiles/filedetails/?id={workshop_id}")
}

pub fn browse_url() -> String {
    format!("https://steamcommunity.com/app/{STEAM_APP_ID}/workshop/")
}

/// The same page in the Steam client, where Subscribe works without signing in to a browser.
pub fn in_steam_client(web_url: &str, workshop_id: Option<u64>) -> String {
    match workshop_id {
        Some(id) => format!("steam://url/CommunityFilePage/{id}"),
        None => format!("steam://openurl/{web_url}"),
    }
}

pub fn search_url(name: &str) -> String {
    let query: String =
        name.bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect();
    format!("https://steamcommunity.com/workshop/browse/?appid={STEAM_APP_ID}&searchtext={query}")
}

/// One entry of the link field: a Workshop page link or a bare ID.
pub fn parse_id(entry: &str) -> Option<u64> {
    let entry = entry.trim();
    let digits = if entry.bytes().all(|byte| byte.is_ascii_digit()) {
        entry
    } else {
        let lowered = entry.to_ascii_lowercase();
        let on_steam = lowered.contains("steamcommunity.com/") && lowered.contains("filedetails");
        let start = on_steam.then(|| lowered.find("id=")).flatten()? + 3;
        let rest = &entry[start..];
        &rest[..rest.bytes().position(|byte| !byte.is_ascii_digit()).unwrap_or(rest.len())]
    };
    digits.parse().ok().filter(|id| *id > 0)
}

pub fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("Gatecrasher/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| Error::Network(error.to_string()))
}

pub fn lookup(client: &reqwest::blocking::Client, workshop_id: u64) -> Result<Item> {
    let response = client
        .post(REQUEST_URL)
        .json(&serde_json::json!({ "url": page_url(workshop_id) }))
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .and_then(|response| response.json::<Value>())
        .map_err(|_| Error::Workshop(Problem::NotResponding))?;
    read_response(workshop_id, &response).map_err(Error::Workshop)
}

/// What an item's public Workshop page lists under "Required items". Neither GGNetwork nor
/// Steam's keyless API says. A page that isn't an item's, such as a removed one, lists nothing.
/// `None` when Steam fails on this page alone; asking too often is an error, as others would fail too.
pub fn required_items(client: &reqwest::blocking::Client, workshop_id: u64) -> Result<Option<Vec<Needed>>> {
    let response =
        client.get(page_url(workshop_id)).send().map_err(|error| Error::Network(error.to_string()))?;
    let status = response.status();
    if !status.is_success() && status != reqwest::StatusCode::TOO_MANY_REQUESTS {
        log::info!("Steam answered {status} for the page of Workshop item {workshop_id}");
        return Ok(None);
    }
    let page = response
        .error_for_status()
        .and_then(reqwest::blocking::Response::text)
        .map_err(|error| Error::Network(error.to_string()))?;
    Ok(Some(read_required(&page, workshop_id)))
}

const REQUIRED_SECTION: &str = "id=\"RequiredItems\"";
const REQUIRED_ITEM: &str = "class=\"requiredItem\"";
const ITEM_LINK: &str = "filedetails/?id=";

fn plain(html: &str) -> String {
    ["&quot;", "&#039;", "&#39;", "&lt;", "&gt;", "&amp;"]
        .iter()
        .zip(["\"", "'", "'", "<", ">", "&"])
        .fold(html.trim().to_owned(), |text, (entity, character)| text.replace(entity, character))
}

fn read_required(page: &str, own_id: u64) -> Vec<Needed> {
    let Some(section) = page.find(REQUIRED_SECTION).map(|start| &page[start..]) else {
        return Vec::new();
    };
    let mut needed: Vec<Needed> = Vec::new();
    for (at, _) in section.match_indices(REQUIRED_ITEM) {
        let linked = section[..at].rfind(ITEM_LINK).map(|link| &section[link + ITEM_LINK.len()..at]);
        let workshop_id = linked.and_then(|link| {
            link[..link.bytes().position(|byte| !byte.is_ascii_digit()).unwrap_or(link.len())].parse().ok()
        });
        let title = section[at..]
            .split_once('>')
            .and_then(|(_, rest)| rest.split_once('<'))
            .map(|(title, _)| plain(title));
        if let (Some(workshop_id), Some(title)) = (workshop_id, title)
            && workshop_id != own_id
            && needed.iter().all(|known| known.workshop_id != workshop_id)
        {
            needed.push(Needed { workshop_id, title });
        }
    }
    needed
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()).filter(|text| !text.is_empty()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn read_response(workshop_id: u64, response: &Value) -> std::result::Result<Item, Problem> {
    let field = |name: &str| response.get(name).and_then(text);
    let game = field("game");
    let over_limit = field("error").is_some_and(|error| error.to_ascii_lowercase().contains("limit"));
    match field("result").as_deref() {
        Some("1") if game.as_deref() == Some(STEAM_APP_ID) => {}
        Some("1") if game.is_some() => return Err(Problem::OtherGame),
        _ if over_limit => return Err(Problem::DailyLimit),
        Some("0") => return Err(Problem::NotFound),
        Some("3") => return Err(Problem::OtherGame),
        Some("4") => return Err(Problem::TooBig),
        Some("5") => return Err(Problem::Refused),
        Some("10") => return Err(Problem::NeedsAccount),
        Some("11") => return Err(Problem::DailyLimit),
        Some("12") => return Err(Problem::AdultContent),
        Some("15") => return Err(Problem::MembersOnly),
        _ => return Err(Problem::NotResponding),
    }
    let ready = field("status").as_deref() == Some("1");
    Ok(Item {
        workshop_id,
        name: field("name").unwrap_or_else(|| workshop_id.to_string()),
        size: field("size").unwrap_or_default(),
        image: field("image"),
        url: field("url").filter(|url| ready && url.starts_with("https://")),
        queue_position: response
            .pointer("/queue/position")
            .and_then(text)
            .and_then(|position| position.parse().ok()),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn steam_client_links() {
        assert_eq!(
            in_steam_client(&page_url(1134256495), Some(1134256495)),
            "steam://url/CommunityFilePage/1134256495"
        );
        assert_eq!(
            in_steam_client(&browse_url(), None),
            "steam://openurl/https://steamcommunity.com/app/268500/workshop/"
        );
    }

    #[test]
    fn accepts_links_and_ids_only() {
        assert_eq!(parse_id(" 1134256495 "), Some(1_134_256_495));
        assert_eq!(
            parse_id("https://steamcommunity.com/sharedfiles/filedetails/?id=1134256495&searchtext="),
            Some(1_134_256_495)
        );
        assert_eq!(parse_id("steamcommunity.com/workshop/filedetails/?id=42"), Some(42));
        assert_eq!(parse_id("https://www.nexusmods.com/xcom2/mods/1?id=5"), None);
        assert_eq!(parse_id("highlander"), None);
        assert_eq!(parse_id(""), None);
    }

    #[test]
    fn reads_a_ready_item() {
        let response = json!({"result":1,"id":"1134256495","game":"268500","name":"X2WOTCCommunityHighlander v1.32.0",
            "image":"https://images.steamusercontent.com/ugc/1/","size":"22 MB","queue":{"position":1,"total":"0"},
            "status":"1","process":"0","url":"https://ouo.io/m0rGdMu"});
        let item = read_response(1_134_256_495, &response).unwrap();
        assert_eq!(item.name, "X2WOTCCommunityHighlander v1.32.0");
        assert_eq!(item.size, "22 MB");
        assert_eq!(item.url.as_deref(), Some("https://ouo.io/m0rGdMu"));
    }

    #[test]
    fn an_item_still_being_prepared_has_no_link() {
        let response = json!({"result":1,"game":268500,"name":"Mod","size":"1 MB","status":"0","url":"","queue":{"position":"4"}});
        let item = read_response(7, &response).unwrap();
        assert_eq!(item.url, None);
        assert_eq!(item.queue_position, Some(4));
    }

    #[test]
    fn maps_refusals_to_problems() {
        assert_eq!(read_response(1, &json!({"result":3,"game":440})), Err(Problem::OtherGame));
        assert_eq!(read_response(1, &json!({"result":3})), Err(Problem::OtherGame));
        assert_eq!(read_response(1, &json!({"result":1,"game":440,"name":"Hat"})), Err(Problem::OtherGame));
        assert_eq!(
            read_response(1, &json!({"result":10,"status":3,"error":"need login to account"})),
            Err(Problem::NeedsAccount)
        );
        assert_eq!(
            read_response(1, &json!({"result":5,"error":"Daily limit reached"})),
            Err(Problem::DailyLimit)
        );
        assert_eq!(read_response(1, &json!({"result":0})), Err(Problem::NotFound));
        assert_eq!(read_response(1, &json!({"result":4})), Err(Problem::TooBig));
        assert_eq!(read_response(1, &json!({"result":5,"status":5})), Err(Problem::Refused));
        assert_eq!(read_response(1, &json!({"result":11})), Err(Problem::DailyLimit));
        assert_eq!(read_response(1, &json!({"result":12})), Err(Problem::AdultContent));
        assert_eq!(read_response(1, &json!({"result":15})), Err(Problem::MembersOnly));
        assert_eq!(read_response(1, &json!({"result":99})), Err(Problem::NotResponding));
        assert_eq!(read_response(1, &json!(null)), Err(Problem::NotResponding));
    }

    #[test]
    fn reads_the_required_items_of_a_workshop_page() {
        let page = "<a href=\"https://steamcommunity.com/sharedfiles/filedetails/?id=5\">Other</a>
            <div class=\"requiredItemsContainer\" id=\"RequiredItems\">
            \t<a href=\"https://steamcommunity.com/workshop/filedetails/?id=1134256495\" target=\"_blank\" data-subscribed=\"0\">
            \t<div class=\"requiredItem\">
            \t\tX2WOTCCommunityHighlander v1.32.0\t\t</div>
            \t</a>
            \t<a href=\"https://steamcommunity.com/workshop/filedetails/?id=667104300\" target=\"_blank\">
            \t<div class=\"requiredItem\">
            \t\t[WotC] Mod Config Menu &amp; &quot;More&quot;</div>
            \t</a>
            </div>";

        assert_eq!(
            read_required(page, 1_289_686_596),
            [
                Needed { workshop_id: 1_134_256_495, title: "X2WOTCCommunityHighlander v1.32.0".into() },
                Needed { workshop_id: 667_104_300, title: "[WotC] Mod Config Menu & \"More\"".into() },
            ]
        );
        assert!(read_required("<div class=\"workshopItemTitle\">Mod</div>", 1).is_empty());
    }

    #[test]
    fn builds_a_workshop_search_link() {
        assert_eq!(
            search_url("Squad Mod+"),
            "https://steamcommunity.com/workshop/browse/?appid=268500&searchtext=Squad%20Mod%2B"
        );
    }
}
