use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::App;
use crate::checks::{self, Finding, Fix};
use crate::crash::Crash;
use crate::error::{Error, Result};
use crate::fixes::Search;
use crate::game::{Game, RootKind};
use crate::install::{free_path, move_folder};
use crate::launch;
use crate::library::{self, Mod};
use crate::modinfo::{self, ModInfo};
use crate::modlist;
use crate::storage::{Change, Recycled, Undo};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRef {
    pub id: i64,
    pub name: String,
}

/// Everything the Mods and Checks screens show for one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub game_id: i64,
    pub mods: Vec<Mod>,
    pub findings: Vec<Finding>,
    pub profile: ProfileRef,
    pub running: bool,
    pub crash: Option<Crash>,
    pub search: Option<Search>,
}

/// The library after a change, with the Activity entry that can undo it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub library: Library,
    pub activity_id: Option<i64>,
}

fn same_names(left: &[String], right: &[String]) -> bool {
    let lowered = |names: &[String]| names.iter().map(|name| name.to_lowercase()).collect::<HashSet<_>>();
    lowered(left) == lowered(right)
}

impl App {
    /// Reads the game's mod folders. `rescan` also measures folder sizes again.
    pub fn library(&self, game_id: i64, rescan: bool) -> Result<Library> {
        let game = self.storage.game(game_id)?;
        if rescan {
            if let Ok(mut sizes) = self.sizes.lock() {
                sizes.retain(|folder, _| !game.mod_roots.iter().any(|root| folder.starts_with(&root.path)));
            }
            self.textures.forget(game.id);
        }
        self.snapshot(&game)
    }

    pub(super) fn snapshot(&self, game: &Game) -> Result<Library> {
        let enabled = modlist::read_enabled(game)?;
        let mut mods = library::scan(game, &enabled, &self.storage.mod_meta(game.id)?, &self.sizes);
        let archived: HashSet<String> = self
            .storage
            .archives()?
            .into_iter()
            .filter(|archive| archive.game_id == Some(game.id) && archive.stored.is_file())
            .map(|archive| archive.dlc_name.to_lowercase())
            .collect();
        for found in &mut mods {
            found.has_archive = archived.contains(&found.dlc_name.to_lowercase());
        }
        self.read_workshop_needs(game.id, &mods);
        self.look_at_textures(game, &mods);
        let findings = checks::run(game, &mods, &self.storage.ignored_findings(game.id)?);
        let crash = self.storage.crash(game.id)?.and_then(|crash| serde_json::from_str(&crash).ok());
        Ok(Library {
            game_id: game.id,
            mods,
            findings,
            profile: self.active_profile(game, &enabled)?,
            running: launch::is_running(),
            crash,
            search: self.search(game.id)?,
        })
    }

    /// The active profile, brought in line with what the ini says is on.
    pub(super) fn active_profile(&self, game: &Game, enabled: &[String]) -> Result<ProfileRef> {
        let profile = match self.storage.active_profile(game.id)? {
            Some(profile) => {
                if !same_names(&profile.mods, enabled) {
                    self.storage.set_profile_mods(profile.id, enabled)?;
                }
                profile
            }
            None => {
                let existing = self.storage.profiles(game.id)?.into_iter().next();
                let profile = match existing {
                    Some(profile) => profile,
                    None => self.storage.add_profile(game.id, "Default", enabled)?,
                };
                self.storage.activate_profile(game.id, profile.id)?;
                profile
            }
        };
        Ok(ProfileRef { id: profile.id, name: profile.name })
    }

    fn outcome(&self, game: &Game, activity_id: i64) -> Result<Outcome> {
        Ok(Outcome { library: self.snapshot(game)?, activity_id: Some(activity_id) })
    }

    /// The mods behind folder keys, refusing folders that aren't in this game's mod folders.
    pub(super) fn infos(game: &Game, keys: &[String]) -> Result<Vec<(PathBuf, ModInfo, RootKind)>> {
        keys.iter()
            .map(|key| {
                let folder = PathBuf::from(key);
                let root = game
                    .mod_roots
                    .iter()
                    .find(|root| folder.parent() == Some(root.path.as_path()))
                    .ok_or_else(|| Error::Invalid(format!("{key} is not in this game's mod folders")))?;
                Ok((folder.clone(), ModInfo::read(&folder)?, root.kind))
            })
            .collect()
    }

    pub fn set_enabled(&self, game_id: i64, keys: &[String], enabled: bool) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let infos = Self::infos(&game, keys)?;
        let previous = modlist::read_enabled(&game)?;
        let changing =
            |name: &String| infos.iter().any(|(_, info, _)| info.dlc_name.eq_ignore_ascii_case(name));
        let mut names: Vec<String> = previous.iter().filter(|name| !changing(name)).cloned().collect();
        if enabled {
            names.extend(infos.iter().map(|(_, info, _)| info.dlc_name.clone()));
        }
        let backup = self.write_enabled(&game, &names)?;
        let mods = infos.into_iter().map(|(_, info, _)| info.title).collect();
        let change = if enabled { Change::TurnedOn { mods } } else { Change::TurnedOff { mods } };
        let activity = self.log(&game, change, Some(Undo::Enabled { mods: previous }), backup)?;
        self.outcome(&game, activity)
    }

    /// Moves mods to the recycle area and turns off the ones that are gone for good.
    pub fn remove_mods(&self, game_id: i64, keys: &[String]) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let infos = Self::infos(&game, keys)?;
        if infos.iter().any(|(_, _, kind)| *kind == RootKind::Workshop) {
            return Err(Error::Invalid("Steam subscriptions are removed by unsubscribing in Steam".into()));
        }
        let (recycled, previous) = self.recycle(&game, &infos)?;
        let mods = infos.into_iter().map(|(_, info, _)| info.title).collect();
        let activity = self.log(
            &game,
            Change::Removed { mods },
            Some(Undo::Removal { recycled, mods: previous }),
            None,
        )?;
        self.outcome(&game, activity)
    }

    /// Recycles folders and rewrites the enabled list. Returns the recycle ids and the list as it was.
    pub(super) fn recycle(
        &self,
        game: &Game,
        infos: &[(PathBuf, ModInfo, RootKind)],
    ) -> Result<(Vec<i64>, Vec<String>)> {
        let previous = modlist::read_enabled(game)?;
        let mut recycled = Vec::new();
        for (folder, info, _) in infos {
            let size = library::folder_size(folder);
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            let stored = self.dirs.recycle().join(self.unique_name("mod")).join(&*name);
            move_folder(folder, &stored)?;
            recycled.push(self.storage.add_recycled(&Recycled {
                id: 0,
                game_id: Some(game.id),
                dlc_name: info.dlc_name.clone(),
                title: info.title.clone(),
                original: folder.clone(),
                stored,
                size,
                removed_at: 0,
            })?);
        }
        let remaining: HashSet<String> = library::mod_folders(&game.mod_roots)
            .iter()
            .filter_map(|(folder, _)| modinfo::find_descriptor(folder).ok())
            .filter_map(|descriptor| Some(descriptor.file_stem()?.to_string_lossy().to_lowercase()))
            .collect();
        let gone = |name: &String| {
            infos.iter().any(|(_, info, _)| info.dlc_name.eq_ignore_ascii_case(name))
                && !remaining.contains(&name.to_lowercase())
        };
        if previous.iter().any(gone) {
            let names: Vec<String> = previous.iter().filter(|name| !gone(name)).cloned().collect();
            self.write_enabled(game, &names)?;
        }
        Ok((recycled, previous))
    }

    /// Puts a recycled mod back where it was. The caller holds the write lock.
    pub(super) fn put_back(&self, id: i64) -> Result<Option<Recycled>> {
        let Some(item) = self.storage.recycled()?.into_iter().find(|item| item.id == id) else {
            return Ok(None);
        };
        move_folder(&item.stored, &free_path(&item.original))?;
        if let Some(holder) = item.stored.parent() {
            let _ = fs::remove_dir(holder);
        }
        self.storage.delete_recycled(id)?;
        Ok(Some(item))
    }

    pub fn apply_fix(&self, game_id: i64, fix: Fix) -> Result<Outcome> {
        match fix {
            Fix::TurnOn { key, .. } => self.set_enabled(game_id, &[key], true),
            Fix::TurnOff { key, .. } => self.set_enabled(game_id, &[key], false),
            Fix::KeepCopy { key, .. } => self.keep_copy(game_id, &key),
            Fix::AddFlag { keys } => self.add_flag(game_id, &keys),
            Fix::EpicPatch => self.apply_epic_patch(game_id),
            Fix::PatchTextures { key, .. } => self.patch_textures(game_id, &key),
            Fix::InstallCore { .. } | Fix::Find { .. } | Fix::Workshop { .. } => {
                Err(Error::Invalid("this fix happens on the Get mods screen".into()))
            }
        }
    }

    fn apply_epic_patch(&self, game_id: i64) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        if self.patch_for_epic(&game)? {
            self.log(&game, Change::EpicPatched, None, None)?;
            self.textures.forget(game.id);
        }
        // The patch has no undo; installing the Highlander again brings back its own files.
        Ok(Outcome { library: self.snapshot(&game)?, activity_id: None })
    }

    fn keep_copy(&self, game_id: i64, key: &str) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let kept = ModInfo::read(Path::new(key))?;
        let others: Vec<String> = library::mod_folders(&game.mod_roots)
            .into_iter()
            .filter(|(folder, kind)| *kind != RootKind::Workshop && folder != Path::new(key))
            .filter(|(folder, _)| {
                ModInfo::read(folder).is_ok_and(|info| info.dlc_name.eq_ignore_ascii_case(&kept.dlc_name))
            })
            .map(|(folder, _)| folder.to_string_lossy().into_owned())
            .collect();
        let (recycled, previous) = self.recycle(&game, &Self::infos(&game, &others)?)?;
        let change = Change::DuplicateResolved { kept: kept.title };
        let activity = self.log(&game, change, Some(Undo::Removal { recycled, mods: previous }), None)?;
        self.outcome(&game, activity)
    }

    fn add_flag(&self, game_id: i64, keys: &[String]) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let infos = Self::infos(&game, keys)?;
        for (folder, ..) in &infos {
            modinfo::set_requires_xpack(folder, true)?;
        }
        let folders = infos.iter().map(|(folder, ..)| folder.clone()).collect();
        let mods = infos.into_iter().map(|(_, info, _)| info.title).collect();
        let activity = self.log(&game, Change::FlagAdded { mods }, Some(Undo::Flag { folders }), None)?;
        self.outcome(&game, activity)
    }

    pub fn ignore_finding(&self, game_id: i64, finding: &str, ignored: bool) -> Result<Library> {
        self.storage.set_finding_ignored(game_id, finding, ignored)?;
        self.library(game_id, false)
    }

    pub fn set_tags(&self, game_id: i64, dlc_name: &str, tags: Vec<String>) -> Result<()> {
        self.storage.update_mod_meta(game_id, dlc_name, |meta| meta.tags = tags)
    }

    /// Keeps the user's own description; `None` or blank text goes back to the mod's.
    pub fn set_description(&self, game_id: i64, dlc_name: &str, description: Option<String>) -> Result<()> {
        let description = description.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
        self.storage.update_mod_meta(game_id, dlc_name, |meta| meta.description = description)
    }

    pub fn set_broken(&self, game_id: i64, dlc_name: &str, broken: bool) -> Result<()> {
        self.storage.update_mod_meta(game_id, dlc_name, |meta| meta.broken = broken)
    }

    /// Reverses an Activity entry. Returns the library of the game it belonged to.
    pub fn undo(&self, activity_id: i64) -> Result<Option<Library>> {
        let _writing = self.exclusive()?;
        let entry = self.storage.activity_entry(activity_id)?;
        let Some(undo) = entry.undo.filter(|_| !entry.undone) else {
            return Err(Error::Invalid("this change can't be undone any more".into()));
        };
        let game = entry.game_id.map(|id| self.storage.game(id)).transpose()?;
        let game = game.ok_or_else(|| Error::NotFound("The game this change was made in".into()))?;
        match undo {
            Undo::Enabled { mods } => drop(self.write_enabled(&game, &mods)?),
            Undo::Profile { profile_id } => {
                let profile = self.storage.profile(profile_id)?;
                self.storage.activate_profile(game.id, profile.id)?;
                self.write_enabled(&game, &profile.mods)?;
            }
            Undo::Install { folders, replaced, mods } => {
                let installed: Vec<String> = folders
                    .iter()
                    .filter(|folder| folder.is_dir())
                    .map(|folder| folder.to_string_lossy().into_owned())
                    .collect();
                self.recycle(&game, &Self::infos(&game, &installed)?)?;
                for id in replaced {
                    self.put_back(id)?;
                }
                self.write_enabled(&game, &mods)?;
            }
            Undo::Removal { recycled, mods } => {
                for id in recycled {
                    self.put_back(id)?;
                }
                self.write_enabled(&game, &mods)?;
            }
            Undo::ProfileDeletion { name, mods } => drop(self.storage.add_profile(game.id, &name, &mods)?),
            Undo::Settings { backup, mods } => self.put_settings_back(&game, &backup, &mods)?,
            Undo::Flag { folders } => {
                for folder in folders.iter().filter(|folder| folder.is_dir()) {
                    modinfo::set_requires_xpack(folder, false)?;
                }
            }
        }
        self.storage.mark_undone(activity_id)?;
        self.textures.forget(game.id);
        Ok(Some(self.snapshot(&game)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Bench;
    use crate::checks::Check;
    use crate::game::{Edition, Store};

    #[test]
    fn an_own_description_outlives_a_mod_update_and_blank_text_drops_it() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "Description=placeholder");
        bench.app.set_description(bench.game.id, "A", Some("  Mine  ".into())).unwrap();
        bench.fake.add_mod("A", "Description=Updated by its author");

        let found = &bench.library().mods[0];
        assert_eq!(found.description, "Updated by its author");
        assert_eq!(found.user_description.as_deref(), Some("Mine"));

        bench.app.set_description(bench.game.id, "A", Some(" ".into())).unwrap();
        assert_eq!(bench.library().mods[0].user_description, None);
    }

    #[test]
    fn switching_a_mod_writes_the_ini_backs_it_up_and_can_be_undone() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "Title=Mod A\r\nRequiresXPACK=true");
        bench.fake.add_mod("B", "RequiresXPACK=true");
        assert_eq!(bench.library().profile.name, "Default");

        let on = bench.app.set_enabled(bench.game.id, &[bench.key("A"), bench.key("B")], true).unwrap();
        assert!(on.library.mods.iter().all(|found| found.enabled));
        let off = bench.app.set_enabled(bench.game.id, &[bench.key("A")], false).unwrap();
        assert_eq!(bench.enabled(), ["B"]);
        assert_eq!(bench.app.storage.active_profile(bench.game.id).unwrap().unwrap().mods, ["B"]);
        assert_eq!(bench.app.storage.backups().unwrap().len(), 1);

        let entry = bench.app.storage.activity_entry(off.activity_id.unwrap()).unwrap();
        assert_eq!(entry.change, Change::TurnedOff { mods: vec!["Mod A".into()] });
        bench.app.undo(entry.id).unwrap();
        assert_eq!(bench.enabled(), ["A", "B"]);
        assert!(bench.app.undo(entry.id).is_err());
    }

    #[test]
    fn on_epic_a_switch_also_ticks_the_mod_in_the_games_launcher() {
        let bench = Bench::epic(Edition::Wotc);
        bench.fake.add_mod("ModA", "RequiresXPACK=true");

        bench.app.set_enabled(bench.game.id, &[bench.key("ModA")], true).unwrap();
        assert!(
            bench.ticked_in_launcher().unwrap().contains("<EnabledWOTCMods>\r\n    <string>MODA</string>")
        );

        bench.app.set_enabled(bench.game.id, &[bench.key("ModA")], false).unwrap();
        assert!(bench.ticked_in_launcher().unwrap().contains("<EnabledWOTCMods />"));
    }

    #[test]
    fn under_wine_the_games_launcher_keeps_its_ticks_in_the_prefix() {
        let bench = Bench::in_prefix(Store::Epic, Edition::Wotc);
        bench.fake.add_mod("ModA", "RequiresXPACK=true");

        bench.app.set_enabled(bench.game.id, &[bench.key("ModA")], true).unwrap();
        let prefix = bench.game.prefix.as_ref().unwrap();
        let file = crate::launcher_list::file_in(&crate::wine::app_data(prefix));
        assert!(fs::read_to_string(file).unwrap().contains("<string>MODA</string>"));
    }

    #[test]
    fn other_stores_leave_the_games_launcher_alone() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("ModA", "RequiresXPACK=true");

        bench.app.set_enabled(bench.game.id, &[bench.key("ModA")], true).unwrap();
        assert_eq!(bench.ticked_in_launcher(), None);
    }

    #[test]
    fn a_folder_outside_the_mod_folders_is_refused() {
        let bench = Bench::new(Edition::Wotc);
        let outside = bench.fake.folder.path().to_string_lossy().into_owned();
        assert!(matches!(bench.app.set_enabled(bench.game.id, &[outside], true), Err(Error::Invalid(_))));
    }

    #[test]
    fn removing_recycles_the_folder_and_undo_brings_it_back_switched_on() {
        let bench = Bench::new(Edition::Wotc);
        let folder = bench.fake.add_mod("A", "RequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap();

        let removed = bench.app.remove_mods(bench.game.id, &[bench.key("A")]).unwrap();
        assert!(!folder.exists() && removed.library.mods.is_empty());
        assert!(bench.enabled().is_empty());
        assert_eq!(bench.app.storage.recycled().unwrap().len(), 1);

        let restored = bench.app.undo(removed.activity_id.unwrap()).unwrap().unwrap();
        assert!(folder.join("A.XComMod").is_file());
        assert!(restored.mods[0].enabled);
        assert!(bench.app.storage.recycled().unwrap().is_empty());
    }

    #[test]
    fn fixes_keep_one_copy_and_add_the_wotc_flag() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "Title=A");
        let copy = bench.fake.add_mod_in(&bench.game.default_mods_dir(), "A copy", "A", "Title=A");
        bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap();

        let kept = bench
            .app
            .apply_fix(bench.game.id, Fix::KeepCopy { key: bench.key("A"), folder: String::new() })
            .unwrap();
        assert!(!copy.exists());
        assert_eq!(bench.enabled(), ["A"]);
        assert!(kept.library.findings.iter().all(|finding| finding.check != Check::Duplicate));

        let flag = kept.library.findings.iter().find(|finding| finding.check == Check::MissingFlag).unwrap();
        let fixed = bench.app.apply_fix(bench.game.id, flag.fixes[0].clone()).unwrap();
        assert!(fixed.library.mods[0].requires_xpack && fixed.library.findings.is_empty());
        let undone = bench.app.undo(fixed.activity_id.unwrap()).unwrap().unwrap();
        assert!(!undone.mods[0].requires_xpack);

        let ignored = bench.app.ignore_finding(bench.game.id, &undone.findings[0].id, true).unwrap();
        assert!(ignored.findings[0].ignored);
    }
}
