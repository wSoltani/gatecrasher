use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{App, Outcome};
use crate::error::{Error, Result};
use crate::game::Edition;
use crate::library;
use crate::modinfo::ModInfo;
use crate::modlist;
use crate::storage::{Change, Profile, Undo};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileFileMod {
    pub dlc_name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub workshop_id: Option<u64>,
    /// Filled in when a file is read: whether this game has the mod.
    #[serde(default, skip_deserializing)]
    pub installed: bool,
}

/// A profile as shared between PCs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileFile {
    pub gatecrasher: u32,
    pub name: String,
    pub edition: Edition,
    pub mods: Vec<ProfileFileMod>,
}

impl App {
    pub fn profiles(&self, game_id: i64) -> Result<Vec<Profile>> {
        let game = self.storage.game(game_id)?;
        self.active_profile(&game, &modlist::read_enabled(&game)?)?;
        self.storage.profiles(game_id)
    }

    fn free_name(&self, game_id: i64, name: &str, except: Option<i64>) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("Give the profile a name".into()));
        }
        let taken = self
            .storage
            .profiles(game_id)?
            .iter()
            .any(|profile| Some(profile.id) != except && profile.name.eq_ignore_ascii_case(name));
        if taken {
            Err(Error::Invalid(format!("A profile named {name} already exists")))
        } else {
            Ok(name.to_owned())
        }
    }

    pub fn create_profile(&self, game_id: i64, name: &str, copy_current: bool) -> Result<Profile> {
        let game = self.storage.game(game_id)?;
        let name = self.free_name(game_id, name, None)?;
        let mods = if copy_current { modlist::read_enabled(&game)? } else { Vec::new() };
        self.storage.add_profile(game_id, &name, &mods)
    }

    pub fn rename_profile(&self, profile_id: i64, name: &str) -> Result<()> {
        let profile = self.storage.profile(profile_id)?;
        let name = self.free_name(profile.game_id, name, Some(profile_id))?;
        self.storage.rename_profile(profile_id, &name)
    }

    pub fn duplicate_profile(&self, profile_id: i64) -> Result<Profile> {
        let profile = self.storage.profile(profile_id)?;
        let taken: Vec<String> = self
            .storage
            .profiles(profile.game_id)?
            .into_iter()
            .map(|other| other.name.to_lowercase())
            .collect();
        let name = std::iter::once(format!("{} copy", profile.name))
            .chain((2..).map(|number| format!("{} copy {number}", profile.name)))
            .find(|name| !taken.contains(&name.to_lowercase()))
            .expect("an unused name exists");
        self.storage.add_profile(profile.game_id, &name, &profile.mods)
    }

    /// Deletes a profile that isn't active. Returns the Activity entry that brings it back.
    pub fn delete_profile(&self, profile_id: i64) -> Result<i64> {
        let profile = self.storage.profile(profile_id)?;
        if profile.active {
            return Err(Error::Invalid("Switch to another profile before deleting this one".into()));
        }
        self.storage.delete_profile(profile_id)?;
        let undo = Undo::ProfileDeletion { name: profile.name.clone(), mods: profile.mods };
        self.storage.log(
            Some(profile.game_id),
            &Change::ProfileDeleted { name: profile.name },
            Some(&undo),
            None,
        )
    }

    pub fn switch_profile(&self, profile_id: i64) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let profile = self.storage.profile(profile_id)?;
        let game = self.storage.game(profile.game_id)?;
        let previous = self.active_profile(&game, &modlist::read_enabled(&game)?)?;
        self.storage.activate_profile(game.id, profile.id)?;
        let backup = self.write_enabled(&game, &profile.mods)?;
        let change = Change::ProfileSwitched { from: previous.name, to: profile.name };
        let activity = self.log(&game, change, Some(Undo::Profile { profile_id: previous.id }), backup)?;
        Ok(Outcome { library: self.snapshot(&game)?, activity_id: Some(activity) })
    }

    pub fn export_profile(&self, profile_id: i64, file: &Path) -> Result<()> {
        let profile = self.storage.profile(profile_id)?;
        let game = self.storage.game(profile.game_id)?;
        let installed: Vec<ModInfo> = library::mod_folders(&game.mod_roots)
            .iter()
            .filter_map(|(folder, _)| ModInfo::read(folder).ok())
            .collect();
        let mods = profile
            .mods
            .iter()
            .map(|name| {
                let info = installed.iter().find(|info| info.dlc_name.eq_ignore_ascii_case(name));
                ProfileFileMod {
                    dlc_name: name.clone(),
                    title: info.map_or_else(|| name.clone(), |info| info.title.clone()),
                    workshop_id: info.and_then(|info| info.workshop_id),
                    installed: false,
                }
            })
            .collect();
        let shared = ProfileFile { gatecrasher: 1, name: profile.name, edition: game.edition, mods };
        fs::write(file, serde_json::to_vec_pretty(&shared)?).map_err(Error::io("write", file))
    }

    /// Reads a shared profile and marks which of its mods this game has.
    pub fn read_profile_file(&self, game_id: i64, file: &Path) -> Result<ProfileFile> {
        let game = self.storage.game(game_id)?;
        let contents = fs::read(file).map_err(Error::io("read", file))?;
        let mut shared: ProfileFile = serde_json::from_slice(&contents)
            .map_err(|_| Error::Invalid("This isn't a Gatecrasher profile file".into()))?;
        let installed: Vec<String> = library::mod_folders(&game.mod_roots)
            .iter()
            .filter_map(|(folder, _)| ModInfo::read(folder).ok())
            .map(|info| info.dlc_name.to_lowercase())
            .collect();
        for listed in &mut shared.mods {
            listed.installed = installed.contains(&listed.dlc_name.to_lowercase());
            if listed.title.is_empty() {
                listed.title.clone_from(&listed.dlc_name);
            }
        }
        Ok(shared)
    }

    /// Saves a shared profile, optionally putting its missing Workshop mods on the waiting list.
    pub fn import_profile(&self, game_id: i64, file: &Path, add_missing: bool) -> Result<Profile> {
        let shared = self.read_profile_file(game_id, file)?;
        let taken: Vec<String> =
            self.storage.profiles(game_id)?.into_iter().map(|profile| profile.name.to_lowercase()).collect();
        let name = std::iter::once(shared.name.clone())
            .chain((2..).map(|number| format!("{} {number}", shared.name)))
            .find(|name| !taken.contains(&name.to_lowercase()))
            .expect("an unused name exists");
        if add_missing {
            for missing in shared.mods.iter().filter(|listed| !listed.installed) {
                if let Some(workshop_id) = missing.workshop_id {
                    self.storage.add_waiting(workshop_id, &missing.title, "", None, false)?;
                }
            }
        }
        let mods: Vec<String> = shared.mods.into_iter().map(|listed| listed.dlc_name).collect();
        let profile = self.storage.add_profile(game_id, &name, &mods)?;
        self.storage.log(Some(game_id), &Change::ProfileImported { name }, None, None)?;
        Ok(profile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Bench;

    #[test]
    fn switching_writes_the_other_set_and_undo_switches_back() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "RequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap();
        let empty = bench.app.create_profile(bench.game.id, " Squad Alpha ", false).unwrap();
        assert_eq!(empty.name, "Squad Alpha");
        assert!(bench.app.create_profile(bench.game.id, "squad alpha", true).is_err());
        assert!(bench.app.create_profile(bench.game.id, "  ", true).is_err());

        let switched = bench.app.switch_profile(empty.id).unwrap();
        assert_eq!(switched.library.profile.name, "Squad Alpha");
        assert!(bench.enabled().is_empty());
        let profiles = bench.app.profiles(bench.game.id).unwrap();
        assert_eq!(profiles.iter().find(|profile| profile.name == "Default").unwrap().mods, ["A"]);

        let back = bench.app.undo(switched.activity_id.unwrap()).unwrap().unwrap();
        assert_eq!(back.profile.name, "Default");
        assert_eq!(bench.enabled(), ["A"]);
    }

    #[test]
    fn a_deleted_profile_can_come_back_and_the_active_one_cannot_be_deleted() {
        let bench = Bench::new(Edition::Wotc);
        let default = bench.library().profile;
        assert!(bench.app.delete_profile(default.id).is_err());
        let copy = bench.app.duplicate_profile(default.id).unwrap();
        assert_eq!(copy.name, "Default copy");
        let activity = bench.app.delete_profile(copy.id).unwrap();
        assert_eq!(bench.app.profiles(bench.game.id).unwrap().len(), 1);
        bench.app.undo(activity).unwrap();
        assert_eq!(bench.app.profiles(bench.game.id).unwrap().len(), 2);
    }

    #[test]
    fn an_exported_profile_imports_elsewhere_with_missing_mods_listed() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "Title=Mod A\r\npublishedFileId=11111111\r\nRequiresXPACK=true");
        bench.fake.add_mod("B", "Title=Mod B\r\npublishedFileId=22222222\r\nRequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("A"), bench.key("B")], true).unwrap();
        let file = bench.fake.folder.path().join("squad.json");
        bench.app.export_profile(bench.library().profile.id, &file).unwrap();

        bench.app.remove_mods(bench.game.id, &[bench.key("B")]).unwrap();
        let shared = bench.app.read_profile_file(bench.game.id, &file).unwrap();
        assert_eq!(shared.mods.iter().map(|listed| listed.installed).collect::<Vec<_>>(), [true, false]);

        let imported = bench.app.import_profile(bench.game.id, &file, true).unwrap();
        assert_eq!(imported.name, "Default 2");
        assert_eq!(imported.mods, ["A", "B"]);
        let waiting = bench.app.storage.waiting().unwrap();
        assert_eq!(
            (waiting.len(), waiting[0].workshop_id, waiting[0].name.as_str()),
            (1, 22_222_222, "Mod B")
        );

        fs::write(&file, "not json").unwrap();
        assert!(matches!(bench.app.read_profile_file(bench.game.id, &file), Err(Error::Invalid(_))));
    }
}
