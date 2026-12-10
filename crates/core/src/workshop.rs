//! Looks Workshop items up on GGNetwork. The download itself happens in the user's browser.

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
    #[error("GGNetwork is not responding")]
    NotResponding,
}

pub fn page_url(workshop_id: u64) -> String {
    format!("https://steamcommunity.com/sharedfiles/filedetails/?id={workshop_id}")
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
    match field("result").as_deref() {
        Some("1") if game.as_deref() == Some(STEAM_APP_ID) => {}
        Some("1" | "3") if game.is_some() => return Err(Problem::OtherGame),
        Some("3") => return Err(Problem::NotFound),
        Some("10") => return Err(Problem::NeedsAccount),
        _ if field("error").is_some_and(|error| error.to_ascii_lowercase().contains("limit")) => {
            return Err(Problem::DailyLimit);
        }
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
        assert_eq!(read_response(1, &json!({"result":3})), Err(Problem::NotFound));
        assert_eq!(
            read_response(1, &json!({"result":10,"status":3,"error":"need login to account"})),
            Err(Problem::NeedsAccount)
        );
        assert_eq!(
            read_response(1, &json!({"result":5,"error":"Daily limit reached"})),
            Err(Problem::DailyLimit)
        );
        assert_eq!(read_response(1, &json!(null)), Err(Problem::NotResponding));
    }

    #[test]
    fn builds_a_workshop_search_link() {
        assert_eq!(
            search_url("Squad Mod+"),
            "https://steamcommunity.com/workshop/browse/?appid=268500&searchtext=Squad%20Mod%2B"
        );
    }
}
