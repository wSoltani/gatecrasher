//! Reads and writes what the Epic Games launcher keeps about XCOM 2 on this PC.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::error::{Error, Result};
use crate::game::EPIC_APP_NAME;

/// Epic's sandbox, catalogue item and app name for XCOM 2, which key its per-game settings.
const SETTINGS_KEY: &str =
    "7ec453d446194b8f8afe82aaa9561211:47c6774a15374b5ba04f86d4541410c7:3be3c4d681bc46b3b8b26c5df3ae0a18";
const GAMES: &str = "games";
const ENABLED: &str = "additionalCommandsEnabled";
const COMMANDS: &str = "additionalCommands";

fn launcher_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("com.epicgames.eglv2"))
}

pub fn settings_file() -> Option<PathBuf> {
    Some(launcher_dir()?.join("settings").join("game-settings.json"))
}

pub fn journal() -> Option<PathBuf> {
    Some(launcher_dir()?.join("installations.jsonl"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Installation {
    artifact_id: String,
    dir: PathBuf,
}

/// Where the launcher installed XCOM 2. Its journal gets a line for every change to an install,
/// and the last line stands.
pub fn install_dir(journal: &Path) -> Option<PathBuf> {
    fs::read_to_string(journal)
        .ok()?
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Installation>(line).ok())
        .find(|entry| entry.artifact_id.eq_ignore_ascii_case(EPIC_APP_NAME))
        .map(|entry| entry.dir)
}

fn is_xcom(key: &str) -> bool {
    key.rsplit(':').next().is_some_and(|app| app.eq_ignore_ascii_case(EPIC_APP_NAME))
}

fn read_settings(file: &Path) -> Result<Map<String, Value>> {
    let text = fs::read_to_string(file).map_err(Error::io("read", file))?;
    match serde_json::from_str(text.trim_start_matches('\u{feff}'))? {
        Value::Object(settings) => Ok(settings),
        _ => Err(Error::Invalid(format!("{} is not a settings file", file.display()))),
    }
}

/// The arguments the user has Epic add when it starts the game.
pub fn launch_arguments(file: &Path) -> Option<String> {
    let settings = read_settings(file).ok()?;
    let (_, game) = settings.get(GAMES)?.as_object()?.iter().find(|(key, _)| is_xcom(key))?;
    let enabled = game.get(ENABLED).and_then(Value::as_bool).unwrap_or(false);
    let arguments = game.get(COMMANDS)?.as_str()?.trim();
    (enabled && !arguments.is_empty()).then(|| arguments.to_owned())
}

/// Has Epic add `arguments` when it starts the game. Epic reads the file at every launch, so
/// this takes effect while the launcher is open.
pub fn set_launch_arguments(file: &Path, arguments: &str) -> Result<()> {
    let mut settings = read_settings(file)?;
    let games = settings
        .entry(GAMES)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| Error::Invalid(format!("{} has no list of games", file.display())))?;
    let key = games.keys().find(|key| is_xcom(key)).cloned().unwrap_or_else(|| SETTINGS_KEY.to_owned());
    let game = games
        .entry(key)
        .or_insert_with(|| json!({ "autoUpdate": true, "priorityDownload": false }))
        .as_object_mut()
        .ok_or_else(|| Error::Invalid(format!("{} has no settings for XCOM 2", file.display())))?;
    let wanted = [(ENABLED, Value::Bool(!arguments.is_empty())), (COMMANDS, Value::from(arguments))];
    if wanted.iter().all(|(name, value)| game.get(*name) == Some(value)) {
        return Ok(());
    }
    for (name, value) in wanted {
        game.insert(name.to_owned(), value);
    }
    let text = serde_json::to_string_pretty(&settings)?;
    fs::write(file, text).map_err(Error::io("write", file))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: &str = r#"{
  "games": {
    "7ec453d446194b8f8afe82aaa9561211:47c6774a15374b5ba04f86d4541410c7:3be3c4d681bc46b3b8b26c5df3ae0a18": {
      "autoUpdate": true,
      "priorityDownload": false,
      "additionalCommandsEnabled": true,
      "additionalCommands": "-noStartUpMovies"
    },
    "aaa:bbb:other": {
      "autoUpdate": false
    }
  },
  "addons": {},
  "cloudSaves": {}
}"#;

    #[test]
    fn changes_only_the_arguments_and_keeps_the_rest_of_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("game-settings.json");
        fs::write(&file, SETTINGS).unwrap();
        assert_eq!(launch_arguments(&file).as_deref(), Some("-noStartUpMovies"));

        set_launch_arguments(&file, "-noStartUpMovies").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), SETTINGS);

        set_launch_arguments(&file, "-log -allowConsole").unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            SETTINGS.replace("-noStartUpMovies", "-log -allowConsole")
        );

        set_launch_arguments(&file, "").unwrap();
        assert_eq!(launch_arguments(&file), None);
        assert!(fs::read_to_string(&file).unwrap().contains(r#""additionalCommandsEnabled": false"#));
    }

    #[test]
    fn adds_the_game_when_epic_has_no_settings_for_it_yet() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("game-settings.json");
        fs::write(&file, r#"{"games":{},"addons":{}}"#).unwrap();
        assert_eq!(launch_arguments(&file), None);

        set_launch_arguments(&file, "-log").unwrap();
        assert_eq!(launch_arguments(&file).as_deref(), Some("-log"));
        assert!(fs::read_to_string(&file).unwrap().contains(SETTINGS_KEY));
        assert!(set_launch_arguments(&folder.path().join("missing.json"), "-log").is_err());
    }

    #[test]
    fn takes_the_install_folder_from_the_last_journal_line() {
        let folder = tempfile::tempdir().unwrap();
        let journal = folder.path().join("installations.jsonl");
        fs::write(
            &journal,
            concat!(
                "{\"version\":1,\"entries\":0}\n",
                "{\"installationId\":\"A\",\"dir\":\"C:\\\\Old\",\"artifactId\":\"3be3c4d681bc46b3b8b26c5df3ae0a18\"}\n",
                "{\"installationId\":\"B\",\"dir\":\"D:\\\\Games\\\\XCOM2\",\"artifactId\":\"944181781611403783aada5d99d23858\"}\n",
                "{\"installationId\":\"A\",\"dir\":\"D:\\\\Games\\\\XCOM2\",\"artifactId\":\"3be3c4d681bc46b3b8b26c5df3ae0a18\"}\n",
            ),
        )
        .unwrap();
        assert_eq!(install_dir(&journal), Some(PathBuf::from("D:\\Games\\XCOM2")));
        assert_eq!(install_dir(&folder.path().join("none.jsonl")), None);
    }
}
