use std::fs;
use std::path::{Path, PathBuf};

use super::{App, Library, Outcome};
use crate::archive::Progress;
use crate::error::{Error, Result};
use crate::fixes::Search;
use crate::game::{GOG_PRODUCT_ID, Game, STEAM_APP_ID, Store};
use crate::install;
use crate::library;
use crate::modlist;
use crate::storage::{Change, Undo};

const SETTINGS_BACKUP: &str = "Config";
const SAVES_BACKUP: &str = "Saves";

impl App {
    pub(super) fn search(&self, game_id: i64) -> Result<Option<Search>> {
        Ok(self.storage.search(game_id)?.and_then(|search| serde_json::from_str(&search).ok()))
    }

    fn set_search(&self, game_id: i64, search: Option<&Search>) -> Result<()> {
        let stored = search.map(serde_json::to_string).transpose()?;
        self.storage.set_search(game_id, stored.as_deref())
    }

    /// A new folder in the backups for one game's copy of something.
    fn fix_backup(&self, game_id: i64, kind: &str) -> Result<PathBuf> {
        let backups = self.dirs.backups();
        fs::create_dir_all(&backups).map_err(Error::io("create", &backups))?;
        Ok(backups.join(self.unique_name(&format!("{kind}-{game_id}"))))
    }

    /// Removes the copies of a game's saves that earlier searches left, keeping `keep`.
    fn forget_saves(&self, game_id: i64, keep: Option<&Path>) {
        let suffix = format!("-{SAVES_BACKUP}-{game_id}");
        let Ok(entries) = fs::read_dir(self.dirs.backups()) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir()
                && entry.file_name().to_string_lossy().ends_with(&suffix)
                && Some(path.as_path()) != keep
            {
                let _ = fs::remove_dir_all(path);
            }
        }
    }

    /// Moves the game's settings folder into the backups, so the game makes a new one at its next
    /// start. The mods that were on stay on.
    pub fn reset_settings(&self, game_id: i64) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        if !game.config_dir.is_dir() {
            return Err(Error::Invalid("The game has no settings to reset yet.".into()));
        }
        let mods = modlist::read_enabled(&game)?;
        let backup = self.fix_backup(game.id, SETTINGS_BACKUP)?;
        install::move_folder(&game.config_dir, &backup)?;
        let logged = self.write_enabled(&game, &mods).and_then(|_| {
            let undo = Undo::Settings { backup: backup.clone(), mods };
            self.log(&game, Change::SettingsReset, Some(undo), None)
        });
        let activity = match logged {
            Ok(activity) => activity,
            Err(error) => {
                let _ = fs::remove_dir_all(&game.config_dir);
                install::move_folder(&backup, &game.config_dir)?;
                return Err(error);
            }
        };
        Ok(Outcome { library: self.snapshot(&game)?, activity_id: Some(activity) })
    }

    /// Undoes a reset. The caller holds the write lock.
    pub(super) fn put_settings_back(&self, game: &Game, backup: &Path, mods: &[String]) -> Result<()> {
        if !backup.is_dir() {
            return Err(Error::NotFound("The settings from before the reset".into()));
        }
        if game.config_dir.exists() {
            fs::remove_dir_all(&game.config_dir).map_err(Error::io("remove", &game.config_dir))?;
        }
        install::move_folder(backup, &game.config_dir)?;
        self.write_enabled(game, mods)?;
        Ok(())
    }

    /// The link that opens the store's check of the game's files. `None` when the store has none.
    pub fn verify_link(&self, game_id: i64) -> Result<Option<String>> {
        Ok(verify_link(&self.storage.game(game_id)?))
    }

    /// Copies the saves and the character pool aside, then turns off half of the mods.
    pub fn find_problem_mod(&self, game_id: i64) -> Result<Library> {
        let _writing = self.exclusive()?;
        if self.search(game_id)?.is_some() {
            return Err(Error::Invalid("A search is already running. Put your mods back to stop it.".into()));
        }
        let game = self.storage.game(game_id)?;
        let saved = modlist::read_enabled(&game)?;
        let mods = library::scan(&game, &saved, &self.storage.mod_meta(game.id)?, &self.sizes);
        if Search::start(game.edition, saved.clone(), &mods, None).is_none() {
            return Err(Error::Invalid(
                "Turn on at least two mods besides the Highlander, then search again.".into(),
            ));
        }
        let backup = self.back_up_saves(&game)?;
        let search = Search::start(game.edition, saved, &mods, backup).expect("checked above");
        self.set_search(game_id, Some(&search))?;
        if let Err(error) = self.write_for_search(&game, &search.enabled()) {
            self.write_for_search(&game, &search.saved)?;
            self.set_search(game_id, None)?;
            return Err(error);
        }
        self.forget_saves(game.id, search.backup.as_deref());
        self.snapshot(&game)
    }

    /// Writes which mods are on for one round. The active profile keeps its own list.
    fn write_for_search(&self, game: &Game, names: &[String]) -> Result<()> {
        self.back_up(Some(game.id), &game.mod_options(), false)?;
        modlist::write_enabled(game, names)?;
        self.tick_in_launcher(game, names)?;
        self.update_engine_ini(game)
    }

    fn back_up_saves(&self, game: &Game) -> Result<Option<PathBuf>> {
        let Some(game_data) = game.config_dir.parent() else { return Ok(None) };
        let folders: Vec<PathBuf> = ["SaveData", "CharacterPool"]
            .iter()
            .map(|name| game_data.join(name))
            .filter(|folder| folder.is_dir())
            .collect();
        if folders.is_empty() {
            return Ok(None);
        }
        let backup = self.fix_backup(game.id, SAVES_BACKUP)?;
        for folder in folders {
            let name = folder.file_name().unwrap_or_default();
            install::copy_folder(&folder, &backup.join(name), &Progress::silent())?;
        }
        Ok(Some(backup))
    }

    /// Takes what the start in `round` showed and sets up the next round.
    pub fn answer_search(&self, game_id: i64, round: u32, still_happens: bool) -> Result<Library> {
        let _writing = self.exclusive()?;
        let mut search = self.running_search(game_id)?;
        if search.round != round || search.found().is_some() {
            return Err(Error::Invalid("That round was already answered.".into()));
        }
        let game = self.storage.game(game_id)?;
        search.answer(still_happens);
        if search.found().is_none() {
            self.write_for_search(&game, &search.enabled())?;
        }
        self.set_search(game_id, Some(&search))?;
        self.snapshot(&game)
    }

    /// Ends a search: every mod that was on goes back on, except the one found if asked.
    pub fn end_search(&self, game_id: i64, turn_off_found: bool) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let search = self.running_search(game_id)?;
        let game = self.storage.game(game_id)?;
        let found: &[String] = match search.found() {
            Some(found) if turn_off_found => found,
            _ => &[],
        };
        let names: Vec<String> = search.saved.iter().filter(|name| !found.contains(name)).cloned().collect();
        self.set_search(game_id, None)?;
        let backup = match self.write_enabled(&game, &names) {
            Ok(backup) => backup,
            Err(error) => {
                self.set_search(game_id, Some(&search))?;
                return Err(error);
            }
        };
        let activity = if found.is_empty() {
            None
        } else {
            let mods = library::scan(&game, &names, &self.storage.mod_meta(game.id)?, &self.sizes);
            let titles = found
                .iter()
                .map(|name| {
                    mods.iter()
                        .find(|each| each.is(name))
                        .map_or_else(|| name.clone(), |each| each.title.clone())
                })
                .collect();
            let undo = Undo::Enabled { mods: search.saved.clone() };
            Some(self.log(&game, Change::TurnedOff { mods: titles }, Some(undo), backup)?)
        };
        Ok(Outcome { library: self.snapshot(&game)?, activity_id: activity })
    }

    fn running_search(&self, game_id: i64) -> Result<Search> {
        self.search(game_id)?.ok_or_else(|| Error::Invalid("No search for a problem mod is running.".into()))
    }
}

fn verify_link(game: &Game) -> Option<String> {
    match game.store {
        Store::Steam => Some(format!("steam://validate/{STEAM_APP_ID}")),
        Store::Gog if game.prefix.is_none() => Some(format!("goggalaxy://openGameView/{GOG_PRODUCT_ID}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Bench;
    use crate::game::Edition;

    #[test]
    fn a_reset_moves_the_settings_aside_keeps_the_mods_on_and_can_be_undone() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "RequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap();
        let settings = bench.game.config_dir.join("XComGameUserSettings.ini");
        fs::write(&settings, "[Settings]\n").unwrap();

        let outcome = bench.app.reset_settings(bench.game.id).unwrap();
        assert!(!settings.exists());
        assert_eq!(bench.enabled(), ["A"]);

        bench.app.undo(outcome.activity_id.unwrap()).unwrap();
        assert!(settings.is_file(), "the old settings are back");
        assert_eq!(bench.enabled(), ["A"]);
    }

    #[test]
    fn a_search_turns_off_halves_and_ends_with_the_mods_put_back() {
        let bench = Bench::new(Edition::Wotc);
        let names = ["A", "B", "C", "D"];
        for name in names {
            bench.fake.add_mod(name, "RequiresXPACK=true");
        }
        let keys: Vec<String> = names.iter().map(|name| bench.key(name)).collect();
        bench.app.set_enabled(bench.game.id, &keys, true).unwrap();
        let saves = bench.game.config_dir.parent().unwrap().join("SaveData");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("save1"), "campaign").unwrap();

        bench.app.find_problem_mod(bench.game.id).unwrap();
        assert_eq!(bench.enabled().len(), 2);
        assert!(
            bench.app.set_enabled(bench.game.id, &keys, true).is_err(),
            "the mods stay as the round has them"
        );
        assert!(bench.app.remove_game(bench.game.id).is_err());
        assert!(bench.app.find_problem_mod(bench.game.id).is_err(), "one search at a time");
        while let Some(search) = bench.app.search(bench.game.id).unwrap() {
            if let Some(found) = search.found() {
                assert_eq!(found, ["C"]);
                assert!(search.backup.as_ref().unwrap().join("SaveData/save1").is_file());
                break;
            }
            let still = bench.enabled().iter().any(|name| name == "C");
            bench.app.answer_search(bench.game.id, search.round, still).unwrap();
            assert!(
                bench.app.answer_search(bench.game.id, search.round, still).is_err(),
                "one answer a round"
            );
        }

        bench.app.end_search(bench.game.id, true).unwrap();
        assert_eq!(bench.enabled(), ["A", "B", "D"]);
        assert!(bench.app.search(bench.game.id).unwrap().is_none());
    }

    #[test]
    fn steam_and_gog_have_a_link_for_checking_files() {
        let mut game = Bench::new(Edition::Wotc).game;
        game.store = Store::Steam;
        assert_eq!(verify_link(&game).as_deref(), Some("steam://validate/268500"));
        game.store = Store::Epic;
        assert_eq!(verify_link(&game), None);
    }
}
