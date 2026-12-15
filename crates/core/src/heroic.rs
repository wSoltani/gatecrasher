//! Heroic Games Launcher, which installs and starts Epic and GOG games on Linux.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::game::{EPIC_APP_NAME, GOG_PRODUCT_ID, Store};

const FLATPAK_ID: &str = "com.heroicgameslauncher.hgl";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub store: Store,
    pub root: PathBuf,
    pub prefix: Option<PathBuf>,
}

/// Heroic's own folders: the regular one and the Flatpak one.
fn config_dirs() -> Vec<PathBuf> {
    let flatpak = dirs::home_dir().map(|home| home.join(".var/app").join(FLATPAK_ID).join("config/heroic"));
    dirs::config_dir().map(|config| config.join("heroic")).into_iter().chain(flatpak).collect()
}

/// The name Heroic gives the game in a store.
fn app_name(store: Store) -> Option<&'static str> {
    match store {
        Store::Epic => Some(EPIC_APP_NAME),
        Store::Gog => Some(GOG_PRODUCT_ID),
        Store::Steam | Store::Other => None,
    }
}

fn runner(store: Store) -> &'static str {
    if store == Store::Gog { "gog" } else { "legendary" }
}

#[derive(Deserialize)]
struct EpicEntry {
    install_path: PathBuf,
}

#[derive(Deserialize)]
struct GogList {
    installed: Vec<GogEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GogEntry {
    app_name: String,
    #[serde(rename = "install_path")]
    install_path: PathBuf,
}

fn read_json<T: for<'de> Deserialize<'de>>(file: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

pub fn installs() -> Vec<Install> {
    config_dirs().iter().flat_map(|config| installs_in(config)).collect()
}

pub fn installs_in(config: &Path) -> Vec<Install> {
    let epic = read_json::<std::collections::HashMap<String, EpicEntry>>(
        &config.join("legendaryConfig/legendary/installed.json"),
    )
    .and_then(|installed| {
        installed
            .into_iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(EPIC_APP_NAME))
            .map(|(_, entry)| entry)
    })
    .map(|entry| (Store::Epic, entry.install_path));
    let gog = read_json::<GogList>(&config.join("gog_store/installed.json"))
        .and_then(|list| list.installed.into_iter().find(|entry| entry.app_name == GOG_PRODUCT_ID))
        .map(|entry| (Store::Gog, entry.install_path));
    epic.into_iter()
        .chain(gog)
        .map(|(store, root)| Install { store, root, prefix: prefix_in(config, store) })
        .collect()
}

/// The Wine prefix Heroic runs the game in: the game's own setting, or Heroic's default.
fn prefix_in(config: &Path, store: Store) -> Option<PathBuf> {
    let app = app_name(store)?;
    let own = read_json::<Value>(&config.join("GamesConfig").join(format!("{app}.json")))
        .and_then(|settings| settings.get(app)?.get("winePrefix")?.as_str().map(str::to_owned));
    let default = || {
        read_json::<Value>(&config.join("config.json")).and_then(|settings| {
            settings.get("defaultSettings")?.get("winePrefix")?.as_str().map(str::to_owned)
        })
    };
    let folder = own.or_else(default)?;
    let folder = match (folder.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(folder),
    };
    Some(crate::wine::resolve(&folder))
}

/// Heroic reads each argument through two rounds of URL decoding.
fn encode_twice(text: &str) -> String {
    encode(&encode(text))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The link that has Heroic start the game with these arguments.
pub fn launch_link(store: Store, arguments: &[String]) -> Option<String> {
    let app = app_name(store)?;
    let mut link = format!("heroic://launch?appName={app}&runner={}", runner(store));
    for argument in arguments {
        link.push_str("&arg=");
        link.push_str(&encode_twice(argument));
    }
    Some(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_epic_and_gog_installs_with_their_prefixes() {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("heroic");
        let legendary = config.join("legendaryConfig/legendary");
        fs::create_dir_all(&legendary).unwrap();
        fs::write(
            legendary.join("installed.json"),
            format!(
                r#"{{"Other": {{"install_path": "/games/Other"}}, "{EPIC_APP_NAME}": {{"app_name": "{EPIC_APP_NAME}", "install_path": "/games/XCOM 2", "platform": "Windows"}}}}"#
            ),
        )
        .unwrap();
        fs::create_dir_all(config.join("gog_store")).unwrap();
        fs::write(
            config.join("gog_store/installed.json"),
            format!(r#"{{"installed": [{{"appName": "{GOG_PRODUCT_ID}", "install_path": "/gog/XCOM 2", "platform": "windows"}}]}}"#),
        )
        .unwrap();
        let prefix = folder.path().join("Prefixes/XCOM 2");
        fs::create_dir_all(prefix.join("pfx/drive_c")).unwrap();
        fs::create_dir_all(config.join("GamesConfig")).unwrap();
        fs::write(
            config.join("GamesConfig").join(format!("{EPIC_APP_NAME}.json")),
            format!(r#"{{"{EPIC_APP_NAME}": {{"winePrefix": "{}"}}, "version": "v0"}}"#, prefix.display()),
        )
        .unwrap();
        fs::write(config.join("config.json"), r#"{"defaultSettings": {"winePrefix": "/shared"}}"#).unwrap();

        assert_eq!(
            installs_in(&config),
            [
                Install {
                    store: Store::Epic,
                    root: "/games/XCOM 2".into(),
                    prefix: Some(prefix.join("pfx"))
                },
                Install { store: Store::Gog, root: "/gog/XCOM 2".into(), prefix: Some("/shared".into()) },
            ]
        );
    }

    #[test]
    fn links_carry_the_arguments() {
        let link =
            launch_link(Store::Gog, &["-review".into(), "-language=INT".into(), "50%".into()]).unwrap();
        assert_eq!(
            link,
            format!(
                "heroic://launch?appName={GOG_PRODUCT_ID}&runner=gog&arg=-review&arg=-language%253DINT&arg=50%2525"
            )
        );
        assert_eq!(launch_link(Store::Steam, &[]), None);
    }
}
