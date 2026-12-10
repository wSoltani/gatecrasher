//! Starts the game, notices when it is running, and reads what the last session left behind.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::error::{Error, Result};
use crate::game::{EPIC_APP_NAME, EXE_NAME, Game, LaunchMethod, LaunchOptions, STEAM_APP_ID, Store};
use crate::text;

/// The game's own launcher runs as `ModLauncher.exe` or `ModLauncherWPF.exe`.
const GAME_LAUNCHER_PREFIX: &str = "modlauncher";

/// How far a launch has got, going by the processes that are running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Nothing,
    /// The game's own launcher, where the player still has to press Play.
    Launcher,
    Game,
}

pub fn shown() -> Shown {
    let Ok(mut system) = System::new() else { return Shown::Nothing };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let mut shown = Shown::Nothing;
    for process in system.processes().values() {
        let name = process.name();
        if name.eq_ignore_ascii_case(EXE_NAME) {
            return Shown::Game;
        }
        if name.to_string_lossy().to_lowercase().starts_with(GAME_LAUNCHER_PREFIX) {
            shown = Shown::Launcher;
        }
    }
    shown
}

pub fn is_running() -> bool {
    shown() == Shown::Game
}

/// Splits extra arguments on spaces, keeping quoted parts together.
fn split_arguments(extra: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for character in extra.chars() {
        match character {
            '"' => quoted = !quoted,
            character if character.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    arguments.push(std::mem::take(&mut current));
                }
            }
            character => current.push(character),
        }
    }
    if !current.is_empty() {
        arguments.push(current);
    }
    arguments
}

pub fn arguments(options: &LaunchOptions) -> Vec<String> {
    let language = options.language.iter().map(|language| format!("-language={language}"));
    options.flags.iter().cloned().chain(language).chain(split_arguments(&options.extra)).collect()
}

/// What the game's own launcher adds whenever Epic starts the game.
const EPIC_FIXED_FLAGS: [&str; 2] = ["-review", "-noRedScreens"];

/// The arguments as one line for Epic's launch options. The Epic build only starts through Epic,
/// so that is the one place arguments reach it from.
pub fn epic_arguments(options: &LaunchOptions) -> String {
    arguments(options)
        .into_iter()
        .filter(|argument| !EPIC_FIXED_FLAGS.iter().any(|fixed| fixed.eq_ignore_ascii_case(argument)))
        .map(
            |argument| {
                if argument.contains(char::is_whitespace) { format!("\"{argument}\"") } else { argument }
            },
        )
        .collect::<Vec<_>>()
        .join(" ")
}

/// How a launch was handed over.
#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    /// `XCom2.exe` was started by Gatecrasher.
    Process,
    /// The store's own launcher takes it from this link.
    Link(String),
}

pub fn store_link(store: Store) -> Option<String> {
    match store {
        Store::Steam => Some(format!("steam://rungameid/{STEAM_APP_ID}")),
        Store::Epic => {
            Some(format!("com.epicgames.launcher://apps/{EPIC_APP_NAME}?action=launch&silent=true"))
        }
        Store::Gog => Some(format!("goggalaxy://openGameView/{}", crate::game::GOG_PRODUCT_ID)),
        Store::Other => None,
    }
}

pub fn start(game: &Game) -> Result<Started> {
    if let (LaunchMethod::Store, Some(link)) = (game.launch_method, store_link(game.store)) {
        return Ok(Started::Link(link));
    }
    let exe = game.exe();
    let folder = exe.parent().ok_or_else(|| Error::NotAGameFolder(game.root.clone()))?;
    Command::new(&exe)
        .args(arguments(&game.launch_options))
        .current_dir(folder)
        .spawn()
        .map_err(Error::io("start", &exe))?;
    Ok(Started::Process)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Crash {
    /// DLC name of the last enabled mod the log mentions.
    pub last_mod: Option<String>,
    pub log: PathBuf,
}

const CRASH_MARKERS: [&str; 4] = ["critical error", "apperror called", "fatal error", "assertion failed"];

/// Reads `Launch.log` after a session and reports a crash when the log says so.
pub fn crash_after(game: &Game, started: SystemTime, enabled: &[String]) -> Option<Crash> {
    let log = game.launch_log();
    let written = fs::metadata(&log).and_then(|meta| meta.modified()).ok()?;
    if written < started {
        return None;
    }
    let contents = text::read(&log).ok()?.text.to_lowercase();
    if !CRASH_MARKERS.iter().any(|marker| contents.contains(marker)) {
        return None;
    }
    let last_mod = enabled
        .iter()
        .filter_map(|name| contents.rfind(&name.to_lowercase()).map(|position| (position, name)))
        .max_by_key(|(position, _)| *position)
        .map(|(_, name)| name.clone());
    Some(Crash { last_mod, log })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Edition;
    use crate::library::fixtures::FakeGame;

    #[test]
    fn builds_arguments_from_flags_language_and_extras() {
        let options = LaunchOptions {
            flags: vec!["-review".into(), "-log".into()],
            language: Some("FRA".into()),
            extra: "  -windowed \"-name=My Squad\" ".into(),
        };
        assert_eq!(arguments(&options), ["-review", "-log", "-language=FRA", "-windowed", "-name=My Squad"]);
        assert_eq!(epic_arguments(&options), "-log -language=FRA -windowed \"-name=My Squad\"");
        assert_eq!(epic_arguments(&LaunchOptions::default()), "");
    }

    #[test]
    fn a_store_launch_hands_over_a_link() {
        let mut fake = FakeGame::new(Edition::Wotc);
        fake.game.store = Store::Epic;
        fake.game.launch_method = LaunchMethod::Store;
        assert!(
            matches!(start(&fake.game), Ok(Started::Link(link)) if link.starts_with("com.epicgames.launcher://"))
        );
    }

    #[test]
    fn names_the_last_mod_in_a_crashed_log() {
        let fake = FakeGame::new(Edition::Wotc);
        let started = SystemTime::now() - std::time::Duration::from_secs(5);
        let log = fake.game.launch_log();
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        let enabled = ["First".to_owned(), "Second".to_owned(), "Unseen".to_owned()];

        fs::write(&log, "Log: loading first\nLog: loading SECOND\nExit: Exiting.\n").unwrap();
        assert_eq!(crash_after(&fake.game, started, &enabled), None);

        fs::write(&log, "Log: loading Second\nLog: loading First\nCritical: appError called: boom\n")
            .unwrap();
        let crash = crash_after(&fake.game, started, &enabled).unwrap();
        assert_eq!(crash.last_mod.as_deref(), Some("First"));
        assert_eq!(
            crash_after(&fake.game, SystemTime::now() + std::time::Duration::from_secs(60), &enabled),
            None
        );
    }
}
