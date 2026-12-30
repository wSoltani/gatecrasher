//! Reads and writes which mods are on, and keeps the game's list of mod folders in step.

use std::path::Path;

use crate::error::Result;
use crate::game::{Game, RootKind, WriteMethod};
use crate::ini::{Ini, IniFile};

const OPTIONS_SECTION: &str = "Engine.XComModOptions";
const ACTIVE_MODS: &str = "ActiveMods";
const ENUMERATOR_SECTION: &str = "Engine.DownloadableContentEnumerator";
const MOD_ROOT_DIRS: &str = "ModRootDirs";
const ENGINE_SECTION: &str = "Engine.Engine";
const CLASS_OVERRIDES: &str = "ModClassOverrides";

fn names_in(file: &Path) -> Result<Vec<String>> {
    if !file.is_file() {
        return Ok(Vec::new());
    }
    Ok(dedupe(IniFile::read(file)?.ini.values(OPTIONS_SECTION, ACTIVE_MODS)))
}

fn dedupe(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for name in names {
        if !name.is_empty() && !kept.iter().any(|known| known.eq_ignore_ascii_case(&name)) {
            kept.push(name);
        }
    }
    kept
}

/// The mods that are on, as the game will see them with the chosen write method.
pub fn read_enabled(game: &Game) -> Result<Vec<String>> {
    let user = game.user_mod_options();
    if game.write_method == WriteMethod::User && user.is_file() {
        return names_in(&user);
    }
    names_in(&game.default_mod_options())
}

/// Every mod either file turns on; used once, when a game is first set up.
pub fn read_enabled_anywhere(game: &Game) -> Result<Vec<String>> {
    let mut names = names_in(&game.user_mod_options())?;
    names.extend(names_in(&game.default_mod_options())?);
    Ok(dedupe(names))
}

pub fn write_enabled(game: &Game, names: &[String]) -> Result<()> {
    write_enabled_with(game, game.write_method, &dedupe(names.iter().cloned()))
}

pub fn write_enabled_with(game: &Game, method: WriteMethod, names: &[String]) -> Result<()> {
    let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    match method {
        WriteMethod::User => {
            let file = game.user_mod_options();
            let default_file = game.default_mod_options();
            let mut options = if file.is_file() {
                IniFile::read(&file)?
            } else if default_file.is_file() {
                IniFile::new(Ini::from_default(&default_file, &game.game_dir())?)
            } else {
                IniFile::new(Ini::default())
            };
            options.ini.set_values(OPTIONS_SECTION, ACTIVE_MODS, ACTIVE_MODS, &quoted);
            stamp(game, &mut options, &file, &default_file);
            options.write(&file)
        }
        WriteMethod::Default => {
            let file = game.default_mod_options();
            let mut options = IniFile::read_or_default(&file)?;
            options.ini.set_values(OPTIONS_SECTION, ACTIVE_MODS, &format!("+{ACTIVE_MODS}"), &quoted);
            options.write(&file)
        }
    }
}

/// Marks a file as up to date with its defaults, so the game keeps it. How Feral's port dates
/// its files is unknown, so a file it made keeps the date it was given.
fn stamp(game: &Game, options: &mut IniFile, file: &Path, default_file: &Path) {
    if !(game.is_managed_by_feral() && file.is_file()) {
        options.ini.stamp(default_file);
    }
}

/// Rewrites the enabled list unchanged, to prove the file can be written.
pub fn test_write(game: &Game, method: WriteMethod) -> Result<()> {
    let file = match method {
        WriteMethod::User => game.user_mod_options(),
        WriteMethod::Default => game.default_mod_options(),
    };
    let existed = file.is_file();
    let names = if existed { names_in(&file)? } else { names_in(&game.default_mod_options())? };
    let before = existed.then(|| std::fs::read(&file)).transpose().ok().flatten();
    let outcome = write_enabled_with(game, method, &names);
    match (&outcome, before) {
        (Err(_), Some(before)) => drop(std::fs::write(&file, before)),
        (Err(_), None) => drop(std::fs::remove_file(&file)),
        _ => {}
    }
    outcome
}

/// A folder as the game names it, which under Wine is a Windows path.
fn engine_path(game: &Game, folder: &Path) -> String {
    let mut path = match &game.prefix {
        Some(prefix) => crate::wine::windows_path(prefix, folder),
        None => folder.to_string_lossy().into_owned(),
    };
    if !path.ends_with(['\\', '/']) {
        path.push('\\');
    }
    path
}

fn same_folders(left: &[String], right: &[String]) -> bool {
    let normalise = |folders: &[String]| {
        let mut folders: Vec<String> = folders
            .iter()
            .map(|folder| folder.replace('/', "\\").trim_end_matches('\\').to_lowercase())
            .collect();
        folders.sort();
        folders
    };
    normalise(left) == normalise(right)
}

/// What the user's `XComEngine.ini` needs before the game starts with the current mods.
///
/// Returns the changed file, or `None` when it is already right. Stale `ModClassOverrides`
/// are dropped because the game rebuilds them from the mods that are on; `ModRootDirs` is
/// only listed once a folder other than the game's own `Mods` is in use. Feral's port finds the
/// Workshop folder by itself, so there only a folder the user added counts.
pub fn engine_update(game: &Game) -> Result<Option<IniFile>> {
    let file = game.user_engine_ini();
    let wanted: Vec<String> = game.mod_roots.iter().map(|root| engine_path(game, &root.path)).collect();
    let feral = game.is_managed_by_feral();
    let extra_roots = game.mod_roots.iter().any(|root| match root.kind {
        RootKind::Default => false,
        RootKind::Workshop => !feral,
        RootKind::Custom => true,
    });

    let mut engine = if file.is_file() {
        IniFile::read(&file)?
    } else if extra_roots && game.default_engine_ini().is_file() {
        IniFile::new(Ini::from_default(&game.default_engine_ini(), &game.game_dir())?)
    } else {
        return Ok(None);
    };

    let listed = engine.ini.values(ENUMERATOR_SECTION, MOD_ROOT_DIRS);
    let mut changed = !file.is_file();
    if (extra_roots || !(listed.is_empty() || feral)) && !same_folders(&listed, &wanted) {
        engine.ini.set_values(ENUMERATOR_SECTION, MOD_ROOT_DIRS, MOD_ROOT_DIRS, &wanted);
        changed = true;
    }
    changed |= engine.ini.remove_key(ENGINE_SECTION, CLASS_OVERRIDES);
    if changed {
        stamp(game, &mut engine, &file, &game.default_engine_ini());
    }
    Ok(changed.then_some(engine))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::game::{Edition, ModRoot};
    use crate::library::fixtures::FakeGame;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn user_method_creates_the_file_from_the_default_and_stamps_it() {
        let fake = FakeGame::new(Edition::Wotc);
        fs::write(
            fake.game.default_mod_options(),
            "[Engine.XComModOptions]\r\n+ActiveMods=\"FromDefault\"\r\n",
        )
        .unwrap();
        assert_eq!(read_enabled(&fake.game).unwrap(), ["FromDefault"]);

        write_enabled(&fake.game, &names(&["A", "B", "a"])).unwrap();
        let written = fs::read_to_string(fake.game.user_mod_options()).unwrap();
        assert!(
            written.contains("[Engine.XComModOptions]\r\nActiveMods=\"A\"\r\nActiveMods=\"B\"\r\n"),
            "{written}"
        );
        assert!(written.contains("[IniVersion]\r\n0="), "{written}");
        assert_eq!(read_enabled(&fake.game).unwrap(), ["A", "B"]);
        assert_eq!(read_enabled_anywhere(&fake.game).unwrap(), ["A", "B", "FromDefault"]);
    }

    #[test]
    fn user_method_keeps_every_other_line() {
        let fake = FakeGame::new(Edition::Wotc);
        fs::write(
            fake.game.user_mod_options(),
            "; mine\r\n[Engine.XComModOptions]\r\nActiveMods=Old\r\nOther=1\r\n\r\n[IniVersion]\r\n0=1.000000\r\n",
        )
        .unwrap();
        write_enabled(&fake.game, &names(&["New"])).unwrap();
        let written = fs::read_to_string(fake.game.user_mod_options()).unwrap();
        assert!(written.starts_with(
            "; mine\r\n[Engine.XComModOptions]\r\nActiveMods=\"New\"\r\nOther=1\r\n\r\n[IniVersion]\r\n0="
        ));
        assert!(!written.contains("0=1.000000"));
    }

    #[test]
    fn default_method_writes_additive_lines_to_the_game_folder() {
        let mut fake = FakeGame::new(Edition::Base);
        fake.game.write_method = WriteMethod::Default;
        write_enabled(&fake.game, &names(&["A", "B"])).unwrap();
        assert_eq!(
            fs::read_to_string(fake.game.default_mod_options()).unwrap(),
            "[Engine.XComModOptions]\r\n+ActiveMods=\"A\"\r\n+ActiveMods=\"B\"\r\n"
        );
        assert!(!fake.game.user_mod_options().exists());
        assert_eq!(read_enabled(&fake.game).unwrap(), ["A", "B"]);
    }

    #[test]
    fn a_file_ferals_port_made_keeps_its_date_and_mod_folders() {
        let mut fake = FakeGame::new(Edition::Wotc);
        fake.game.data_dir = Some(fake.game.game_dir());
        let options = fake.game.user_mod_options();
        fs::write(&options, "[Engine.XComModOptions]\r\n\r\n[IniVersion]\r\n0=1.000000\r\n").unwrap();
        write_enabled(&fake.game, &names(&["A"])).unwrap();
        let written = fs::read_to_string(&options).unwrap();
        assert!(written.contains("ActiveMods=\"A\"") && written.contains("0=1.000000"), "{written}");

        let workshop = fake.folder.path().join("268500");
        fake.game.mod_roots.push(ModRoot { path: workshop, kind: RootKind::Workshop });
        fs::write(
            fake.game.user_engine_ini(),
            "[Engine.DownloadableContentEnumerator]\r\nModRootDirs=Ferals\r\n",
        )
        .unwrap();
        assert!(engine_update(&fake.game).unwrap().is_none());
    }

    #[test]
    fn a_failed_write_test_leaves_nothing_behind() {
        let fake = FakeGame::new(Edition::Wotc);
        test_write(&fake.game, WriteMethod::User).unwrap();
        assert!(fake.game.user_mod_options().is_file());

        let mut broken = fake.game.clone();
        broken.config_dir = fake.game.default_mod_options();
        assert!(test_write(&broken, WriteMethod::User).is_err());
    }

    #[test]
    fn engine_ini_lists_extra_folders_and_loses_stale_overrides() {
        let mut fake = FakeGame::new(Edition::Wotc);
        assert!(engine_update(&fake.game).unwrap().is_none());

        fs::write(
            fake.game.user_engine_ini(),
            "[Engine.Engine]\r\nModClassOverrides=(BaseGameClass=\"A\",ModClass=\"B\")\r\nKeep=1\r\n",
        )
        .unwrap();
        let cleaned = engine_update(&fake.game).unwrap().unwrap();
        assert!(cleaned.ini.values("Engine.Engine", "ModClassOverrides").is_empty());
        assert_eq!(cleaned.ini.values("Engine.Engine", "Keep"), ["1"]);
        cleaned.write(&fake.game.user_engine_ini()).unwrap();
        assert!(engine_update(&fake.game).unwrap().is_none());

        let extra = fake.folder.path().join("MoreMods");
        fake.game.mod_roots.push(ModRoot { path: extra.clone(), kind: RootKind::Custom });
        let listed = engine_update(&fake.game).unwrap().unwrap();
        let folders = listed.ini.values(ENUMERATOR_SECTION, MOD_ROOT_DIRS);
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[1], format!("{}\\", extra.display()));
        listed.write(&fake.game.user_engine_ini()).unwrap();
        assert!(engine_update(&fake.game).unwrap().is_none());
    }

    #[test]
    fn under_wine_extra_folders_are_listed_as_the_game_sees_them() {
        let mut fake = FakeGame::new(Edition::Wotc);
        let prefix = fake.folder.path().join("pfx");
        fake.game.prefix = Some(prefix.clone());
        let extra = fake.folder.path().join("MoreMods");
        fake.game.mod_roots.push(ModRoot { path: extra.clone(), kind: RootKind::Custom });
        fs::write(fake.game.user_engine_ini(), "[Engine.Engine]\r\n").unwrap();
        let listed = engine_update(&fake.game).unwrap().unwrap();
        let folders = listed.ini.values(ENUMERATOR_SECTION, MOD_ROOT_DIRS);
        assert_eq!(folders[1], format!("{}\\", crate::wine::windows_path(&prefix, &extra)));
        assert!(folders.iter().all(|folder| folder.starts_with("Z:\\")));
    }
}
