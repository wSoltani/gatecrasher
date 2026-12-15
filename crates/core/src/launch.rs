//! Starts the game, notices when it is running, and reads what the last session left behind.

use std::process::Command;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::error::{Error, Result};
use crate::game::{EPIC_APP_NAME, EXE_NAME, Game, LaunchMethod, LaunchOptions, STEAM_APP_ID, Store};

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
        if is_game(&name.to_string_lossy()) {
            return Shown::Game;
        }
        if name.to_string_lossy().to_lowercase().starts_with(GAME_LAUNCHER_PREFIX) {
            shown = Shown::Launcher;
        }
    }
    shown
}

/// `XCom2.exe`, or on a Mac Feral's `XCOM 2` and `XCOM 2 WotC` apps.
fn is_game(name: &str) -> bool {
    name.eq_ignore_ascii_case(EXE_NAME)
        || (cfg!(target_os = "macos") && name.replace(' ', "").to_lowercase().starts_with("xcom2"))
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
        // Opens the game's page, where the player picks the edition. War of the Chosen is a DLC
        // product on GOG, so Galaxy's own run command may start the base game.
        Store::Gog => Some(format!("goggalaxy://openGameView/{}", crate::game::GOG_PRODUCT_ID)),
        Store::Other => None,
    }
}

pub fn start(game: &Game) -> Result<Started> {
    if game.prefix.is_some() {
        return start_in_prefix(game);
    }
    if let (LaunchMethod::Store, Some(link)) = (game.launch_method, store_link(game.store)) {
        return Ok(Started::Link(link));
    }
    let exe = game.exe();
    if exe.is_dir() {
        Command::new("open")
            .arg("-a")
            .arg(&exe)
            .arg("--args")
            .args(arguments(&game.launch_options))
            .spawn()
            .map_err(Error::io("start", &exe))?;
        return Ok(Started::Process);
    }
    let folder = exe.parent().ok_or_else(|| Error::NotAGameFolder(game.root.clone()))?;
    Command::new(&exe)
        .args(arguments(&game.launch_options))
        .current_dir(folder)
        .spawn()
        .map_err(Error::io("start", &exe))?;
    Ok(Started::Process)
}

/// A Windows copy on Linux only starts through the launcher that runs it under Wine: Steam
/// for Proton, Heroic for Epic and GOG. Both take the arguments along.
fn start_in_prefix(game: &Game) -> Result<Started> {
    let arguments = arguments(&game.launch_options);
    if game.store != Store::Steam {
        return crate::heroic::launch_link(game.store, &arguments)
            .map(Started::Link)
            .ok_or_else(|| Error::Invalid("Start this copy from the launcher that installed it.".into()));
    }
    let Some(mut steam) = steam_command() else {
        return Ok(Started::Link(format!("steam://rungameid/{STEAM_APP_ID}")));
    };
    for (name, _) in std::env::vars_os() {
        if leaks_from_bundle(&name.to_string_lossy()) {
            steam.env_remove(name);
        }
    }
    steam.arg("-applaunch").arg(STEAM_APP_ID).args(arguments);
    steam.spawn().map_err(Error::io("start", "steam"))?;
    Ok(Started::Process)
}

/// Steam as installed, or as a Flatpak.
fn steam_command() -> Option<Command> {
    let on_path = |name: &str| {
        std::env::var_os("PATH")
            .is_some_and(|paths| std::env::split_paths(&paths).any(|folder| folder.join(name).is_file()))
    };
    if on_path("steam") {
        Some(Command::new("steam"))
    } else if on_path("flatpak")
        && dirs::home_dir().is_some_and(|home| home.join(".var/app/com.valvesoftware.Steam").is_dir())
    {
        let mut flatpak = Command::new("flatpak");
        flatpak.args(["run", "com.valvesoftware.Steam"]);
        Some(flatpak)
    } else {
        None
    }
}

/// Settings the AppImage sets for its own libraries, which would break a program started from it.
fn leaks_from_bundle(name: &str) -> bool {
    ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "LD_LIBRARY_PATH", "LD_PRELOAD", "PYTHONHOME", "PERLLIB"]
        .contains(&name)
        || ["GTK_", "GDK_", "GIO_", "GSETTINGS_"].iter().any(|start| name.starts_with(start))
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
    fn under_wine_heroic_starts_epic_and_gog_copies_with_the_arguments() {
        let mut fake = FakeGame::new(Edition::Wotc);
        fake.game.prefix = Some(fake.folder.path().join("pfx"));
        fake.game.store = Store::Gog;
        let link = format!("heroic://launch?appName={}&runner=gog&arg=-review", crate::game::GOG_PRODUCT_ID);
        assert!(matches!(start(&fake.game), Ok(Started::Link(started)) if started.starts_with(&link)));
        fake.game.store = Store::Other;
        assert!(start(&fake.game).is_err());
    }

    #[test]
    fn programs_started_from_the_app_image_lose_its_library_settings() {
        assert!(leaks_from_bundle("LD_LIBRARY_PATH") && leaks_from_bundle("GDK_BACKEND"));
        assert!(!leaks_from_bundle("HOME") && !leaks_from_bundle("XDG_DATA_DIRS"));
    }
}
