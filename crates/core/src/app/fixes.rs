use std::fs;
use std::path::{Path, PathBuf};

use super::{App, Library, Outcome};
use crate::archive::Progress;
use crate::error::{Error, Result};
use crate::fixes::{GuidedFix, Reset, ResetStep, Search};
use crate::game::{GOG_PRODUCT_ID, Game, STEAM_APP_ID, Store};
use crate::install;
use crate::library;
use crate::modlist;
use crate::storage::Change;

const SETTINGS_BACKUP: &str = "Config";
const SAVES_BACKUP: &str = "Saves";

impl App {
    pub(super) fn guided_fix(&self, game_id: i64) -> Result<Option<GuidedFix>> {
        Ok(self.storage.guided_fix(game_id)?.and_then(|fix| serde_json::from_str(&fix).ok()))
    }

    fn set_guided_fix(&self, game_id: i64, fix: Option<&GuidedFix>) -> Result<()> {
        let stored = fix.map(serde_json::to_string).transpose()?;
        self.storage.set_guided_fix(game_id, stored.as_deref())
    }

    fn no_fix_running(&self, game_id: i64) -> Result<()> {
        match self.guided_fix(game_id)? {
            Some(_) => {
                Err(Error::Invalid("Another fix is still in progress. Finish or cancel it first.".into()))
            }
            None => Ok(()),
        }
    }

    /// Writes which mods are on for one start of a fix. The active profile keeps its own list.
    fn write_for_fix(&self, game: &Game, names: &[String]) -> Result<()> {
        self.back_up(Some(game.id), &game.mod_options(), false)?;
        modlist::write_enabled(game, names)?;
        self.tick_in_launcher(game, names)?;
        self.update_engine_ini(game)
    }

    /// A folder in the backups for a fix's copy, replacing the copy an earlier fix of this kind left.
    fn fix_backup(&self, kind: &str) -> Result<PathBuf> {
        let backups = self.dirs.backups();
        fs::create_dir_all(&backups).map_err(Error::io("create", &backups))?;
        let suffix = format!("-{kind}");
        for entry in fs::read_dir(&backups).map_err(Error::io("read", &backups))?.flatten() {
            if entry.path().is_dir() && entry.file_name().to_string_lossy().ends_with(&suffix) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        Ok(backups.join(self.unique_name(kind)))
    }

    /// Moves the game's settings folder aside and turns every mod off for the first of three starts.
    pub fn reset_settings(&self, game_id: i64) -> Result<Library> {
        let _writing = self.exclusive()?;
        self.no_fix_running(game_id)?;
        self.start_reset(game_id)
    }

    fn start_reset(&self, game_id: i64) -> Result<Library> {
        let game = self.storage.game(game_id)?;
        let saved = modlist::read_enabled(&game)?;
        let backup = if game.config_dir.is_dir() {
            let backup = self.fix_backup(SETTINGS_BACKUP)?;
            install::move_folder(&game.config_dir, &backup)?;
            Some(backup)
        } else {
            None
        };
        self.write_for_fix(&game, &[])?;
        self.log(&game, Change::SettingsReset, None, None)?;
        self.set_guided_fix(
            game_id,
            Some(&GuidedFix::Reset(Reset { step: ResetStep::NoMods, saved, backup })),
        )?;
        self.snapshot(&game)
    }

    /// Puts the settings folder from before the reset back, with the mods that were on.
    pub fn restore_settings(&self, game_id: i64) -> Result<Library> {
        let _writing = self.exclusive()?;
        let Some(GuidedFix::Reset(reset)) = self.guided_fix(game_id)? else {
            return Err(Error::Invalid("No reset of the game's settings to undo.".into()));
        };
        let game = self.storage.game(game_id)?;
        if let Some(backup) = reset.backup.as_deref().filter(|backup| backup.is_dir()) {
            if game.config_dir.exists() {
                fs::remove_dir_all(&game.config_dir).map_err(Error::io("remove", &game.config_dir))?;
            }
            install::move_folder(backup, &game.config_dir)?;
        }
        self.write_for_fix(&game, &reset.saved)?;
        self.log(&game, Change::SettingsRestored, None, None)?;
        self.set_guided_fix(game_id, None)?;
        self.snapshot(&game)
    }

    /// Opens the store's check of the game's files. Returns the link to open, if the store has one.
    pub fn verify_files(&self, game_id: i64) -> Result<Option<String>> {
        self.no_fix_running(game_id)?;
        let game = self.storage.game(game_id)?;
        if game.store == Store::Other {
            return Err(Error::Invalid("Only the store you bought XCOM 2 from can check its files.".into()));
        }
        self.set_guided_fix(game_id, Some(&GuidedFix::Verify { store: game.store }))?;
        Ok(verify_link(&game))
    }

    /// After the store's check: the guide says to reset the game's settings next.
    pub fn files_verified(&self, game_id: i64) -> Result<Library> {
        let _writing = self.exclusive()?;
        if !matches!(self.guided_fix(game_id)?, Some(GuidedFix::Verify { .. })) {
            return Err(Error::Invalid("No check of the game's files is in progress.".into()));
        }
        self.set_guided_fix(game_id, None)?;
        self.start_reset(game_id)
    }

    /// Copies the saves and the character pool aside, then turns off half of the mods.
    pub fn find_problem_mod(&self, game_id: i64) -> Result<Library> {
        let _writing = self.exclusive()?;
        self.no_fix_running(game_id)?;
        let game = self.storage.game(game_id)?;
        let saved = modlist::read_enabled(&game)?;
        let mods = library::scan(&game, &saved, &self.storage.mod_meta(game.id)?, &self.sizes);
        let ready = Search::start(game.edition, saved.clone(), &mods, None);
        if ready.is_none() {
            return Err(Error::Invalid(
                "Turn on at least two mods besides the Highlander, then search again.".into(),
            ));
        }
        let backup = self.back_up_saves(&game)?;
        let search = Search::start(game.edition, saved, &mods, backup).expect("checked above");
        self.write_for_fix(&game, &search.enabled())?;
        self.set_guided_fix(game_id, Some(&GuidedFix::Search(search)))?;
        self.snapshot(&game)
    }

    fn back_up_saves(&self, game: &Game) -> Result<Option<PathBuf>> {
        let Some(game_data) = game.config_dir.parent() else { return Ok(None) };
        let saves = game_data.join("SaveData");
        let pool = game_data.join("CharacterPool");
        if !saves.is_dir() && !pool.is_dir() {
            return Ok(None);
        }
        let backup = self.fix_backup(SAVES_BACKUP)?;
        for folder in [saves, pool] {
            if folder.is_dir() {
                copy_into(&folder, &backup)?;
            }
        }
        Ok(Some(backup))
    }

    /// Takes what the last start showed and sets up the next one.
    pub fn answer_search(&self, game_id: i64, still_happens: bool) -> Result<Library> {
        let _writing = self.exclusive()?;
        let Some(GuidedFix::Search(mut search)) = self.guided_fix(game_id)? else {
            return Err(Error::Invalid("No search for a problem mod is in progress.".into()));
        };
        let game = self.storage.game(game_id)?;
        search.answer(still_happens);
        if search.found().is_none() {
            self.write_for_fix(&game, &search.enabled())?;
        }
        self.set_guided_fix(game_id, Some(&GuidedFix::Search(search)))?;
        self.snapshot(&game)
    }

    /// Ends a search: every mod that was on goes back on, except the one found if asked.
    pub fn end_search(&self, game_id: i64, turn_off_found: bool) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let Some(GuidedFix::Search(search)) = self.guided_fix(game_id)? else {
            return Err(Error::Invalid("No search for a problem mod is in progress.".into()));
        };
        let game = self.storage.game(game_id)?;
        let found = search.found().filter(|_| turn_off_found).map(str::to_owned);
        let names: Vec<String> =
            search.saved.iter().filter(|name| Some(*name) != found.as_ref()).cloned().collect();
        let backup = self.write_enabled(&game, &names)?;
        self.set_guided_fix(game_id, None)?;
        let activity = match found {
            Some(found) => {
                let title = library::scan(&game, &names, &self.storage.mod_meta(game.id)?, &self.sizes)
                    .into_iter()
                    .find(|each| each.is(&found))
                    .map_or(found, |each| each.title);
                let undo = crate::storage::Undo::Enabled { mods: search.saved.clone() };
                Some(self.log(&game, Change::TurnedOff { mods: vec![title] }, Some(undo), backup)?)
            }
            None => None,
        };
        Ok(Outcome { library: self.snapshot(&game)?, activity_id: activity })
    }

    /// Closes a finished reset or a store check, or cancels a check before it is done.
    pub fn close_fix(&self, game_id: i64) -> Result<Library> {
        match self.guided_fix(game_id)? {
            Some(GuidedFix::Reset(reset)) if reset.step != ResetStep::Done => {
                return Err(Error::Invalid(
                    "The reset isn't finished. Put the old settings back to stop it.".into(),
                ));
            }
            Some(GuidedFix::Search(_)) => {
                return Err(Error::Invalid("Put your mods back to stop the search.".into()));
            }
            _ => self.set_guided_fix(game_id, None)?,
        }
        self.snapshot(&self.storage.game(game_id)?)
    }

    /// Moves a reset on once a game session has ended.
    pub(super) fn fix_after_session(&self, game: &Game) -> Result<()> {
        let Some(GuidedFix::Reset(mut reset)) = self.guided_fix(game.id)? else { return Ok(()) };
        reset.step = reset.step.next();
        if reset.step == ResetStep::WithMods {
            let _writing = self.exclusive()?;
            self.write_for_fix(game, &reset.saved)?;
        }
        self.set_guided_fix(game.id, Some(&GuidedFix::Reset(reset)))
    }
}

/// Where the store checks this copy's files. Epic has no link for it.
fn verify_link(game: &Game) -> Option<String> {
    match game.store {
        Store::Steam => Some(format!("steam://validate/{STEAM_APP_ID}")),
        Store::Gog if game.prefix.is_none() => Some(format!("goggalaxy://openGameView/{GOG_PRODUCT_ID}")),
        _ => None,
    }
}

fn copy_into(folder: &Path, into: &Path) -> Result<()> {
    let name = folder.file_name().unwrap_or_default();
    install::copy_folder(folder, &into.join(name), &Progress::silent())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Bench;
    use crate::game::Edition;

    #[test]
    fn a_reset_moves_the_settings_aside_and_brings_the_mods_back_for_the_last_start() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "RequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap();
        let settings = bench.game.config_dir.join("XComGameUserSettings.ini");
        fs::write(&settings, "[Settings]\nFramerateSmoothing=true\n").unwrap();

        let library = bench.app.reset_settings(bench.game.id).unwrap();
        assert!(!settings.exists());
        assert!(bench.enabled().is_empty());
        let Some(GuidedFix::Reset(reset)) = library.fix else { panic!("a reset is running") };
        assert_eq!(reset.step, ResetStep::NoMods);
        assert!(reset.backup.as_ref().unwrap().join("XComGameUserSettings.ini").is_file());
        assert!(bench.app.reset_settings(bench.game.id).is_err(), "one fix at a time");

        bench.app.fix_after_session(&bench.game).unwrap();
        assert!(bench.enabled().is_empty(), "the second start is still without mods");
        bench.app.fix_after_session(&bench.game).unwrap();
        assert_eq!(bench.enabled(), ["A"]);
        bench.app.fix_after_session(&bench.game).unwrap();
        let Some(GuidedFix::Reset(reset)) = bench.app.guided_fix(bench.game.id).unwrap() else { panic!() };
        assert_eq!(reset.step, ResetStep::Done);

        bench.app.restore_settings(bench.game.id).unwrap();
        assert!(settings.is_file(), "the old settings are back");
        assert_eq!(bench.enabled(), ["A"]);
        assert!(bench.app.guided_fix(bench.game.id).unwrap().is_none());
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
        while let Some(GuidedFix::Search(search)) = bench.app.guided_fix(bench.game.id).unwrap() {
            if search.found().is_some() {
                assert_eq!(search.found(), Some("C"));
                assert!(search.backup.as_ref().unwrap().join("SaveData/save1").is_file());
                break;
            }
            let still = bench.enabled().iter().any(|name| name == "C");
            bench.app.answer_search(bench.game.id, still).unwrap();
        }

        bench.app.end_search(bench.game.id, true).unwrap();
        assert_eq!(bench.enabled(), ["A", "B", "D"]);
        assert!(bench.app.guided_fix(bench.game.id).unwrap().is_none());
    }

    #[test]
    fn a_store_check_leads_into_a_reset() {
        let bench = Bench::new(Edition::Wotc);
        let mut game = bench.game.clone();
        game.store = Store::Steam;
        assert_eq!(verify_link(&game).as_deref(), Some("steam://validate/268500"));
        game.store = Store::Epic;
        assert_eq!(verify_link(&game), None);
    }
}
