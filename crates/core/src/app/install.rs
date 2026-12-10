use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{App, Outcome};
use crate::archive;
use crate::error::{Error, Result};
use crate::game::{Edition, Game, RootKind};
use crate::install::{Candidate, copy_folder, find_mods, free_path, leading_id, move_folder};
use crate::library::{self, highlander};
use crate::modinfo::ModInfo;
use crate::modlist;
use crate::storage::{Change, Source, Undo, now};

/// An archive or folder that was looked into and waits for the person's answer.
pub(super) struct Plan {
    source: PathBuf,
    staging: Option<PathBuf>,
    candidates: Vec<Candidate>,
}

/// The mods of one install that go into the same game.
struct Batch<'plan> {
    candidates: Vec<&'plan Candidate>,
    /// Recycle entries of the copies this install replaced.
    replaced: Vec<i64>,
    /// The mods that were on before the install touched anything.
    enabled: Vec<String>,
}

impl Batch<'_> {
    fn new(enabled: Vec<String>) -> Self {
        Self { candidates: Vec::new(), replaced: Vec::new(), enabled }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedMod {
    pub dlc_name: String,
    pub title: String,
    pub size: u64,
    pub requires_xpack: bool,
    pub workshop_id: Option<u64>,
    /// The folder name in the archive, when the mod will be installed under another one.
    pub archive_folder: Option<String>,
    /// Title of the copy already installed in this game.
    pub installed: Option<String>,
    /// The War of the Chosen game on the same install, when the mod is built for it and this is the base game.
    pub other_game: Option<i64>,
    /// Required mods that aren't installed.
    pub needs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPlan {
    pub token: String,
    pub source_name: String,
    pub mods: Vec<PlannedMod>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallChoice {
    pub dlc_name: String,
    pub replace: bool,
    /// Install into this game instead of the one the dialog was opened for.
    pub game_id: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRequest {
    pub token: String,
    pub mods: Vec<InstallChoice>,
    pub turn_on: bool,
    pub keep_archive: bool,
    pub source: Source,
    pub version: Option<String>,
}

impl App {
    /// Opens an archive or folder and lists the mods in it. Nothing is installed yet.
    pub fn inspect_install(&self, game_id: i64, source: &Path) -> Result<InstallPlan> {
        let game = self.storage.game(game_id)?;
        let token = self.unique_name("install");
        let staging = if source.is_dir() {
            None
        } else {
            let staging = self.dirs.staging().join(&token);
            if let Err(error) = archive::extract(source, &staging) {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
            Some(staging)
        };
        let candidates = find_mods(staging.as_deref().unwrap_or(source));
        if candidates.is_empty() {
            if let Some(staging) = &staging {
                let _ = fs::remove_dir_all(staging);
            }
            return Err(Error::NoMod);
        }

        let installed: Vec<ModInfo> = library::mod_folders(&game.mod_roots)
            .iter()
            .filter_map(|(folder, _)| ModInfo::read(folder).ok())
            .collect();
        let is_installed = |name: &str| installed.iter().any(|info| info.dlc_name.eq_ignore_ascii_case(name));
        let arriving = |name: &str| {
            candidates.iter().any(|candidate| candidate.info.dlc_name.eq_ignore_ascii_case(name))
        };
        let wotc_sibling = (game.edition == Edition::Base)
            .then(|| {
                self.storage
                    .games()
                    .ok()?
                    .into_iter()
                    .find(|other| other.root == game.root && other.edition == Edition::Wotc)
            })
            .flatten();

        let mods = candidates
            .iter()
            .map(|candidate| {
                let info = &candidate.info;
                let needs = needs_of(&candidate.folder, game.edition)
                    .into_iter()
                    .filter(|name| !is_installed(name) && !arriving(name))
                    .collect();
                PlannedMod {
                    dlc_name: info.dlc_name.clone(),
                    title: info.title.clone(),
                    size: candidate.size,
                    requires_xpack: info.requires_xpack,
                    workshop_id: candidate.workshop_id(),
                    archive_folder: Some(candidate.folder_name())
                        .filter(|name| staging.is_some() && *name != info.dlc_name && *name != token),
                    installed: installed
                        .iter()
                        .find(|known| known.dlc_name.eq_ignore_ascii_case(&info.dlc_name))
                        .map(|known| known.title.clone()),
                    other_game: wotc_sibling.as_ref().filter(|_| info.requires_xpack).map(|other| other.id),
                    needs,
                }
            })
            .collect();
        let plan = InstallPlan {
            source_name: source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            token: token.clone(),
            mods,
        };
        self.plans
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(token, Plan { source: source.to_owned(), staging, candidates });
        Ok(plan)
    }

    pub fn cancel_install(&self, token: &str) {
        let plan = self.plans.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(token);
        if let Some(staging) = plan.and_then(|plan| plan.staging) {
            let _ = fs::remove_dir_all(staging);
        }
    }

    pub fn install(&self, game_id: i64, request: &InstallRequest) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let plan = self
            .plans
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&request.token)
            .ok_or_else(|| Error::NotFound("That install".into()))?;
        let outcome = self.run_install(game_id, request, &plan);
        if let Some(staging) = &plan.staging {
            let _ = fs::remove_dir_all(staging);
        }
        outcome
    }

    fn run_install(&self, game_id: i64, request: &InstallRequest, plan: &Plan) -> Result<Outcome> {
        let mut batches: HashMap<i64, Batch> = HashMap::new();
        for choice in &request.mods {
            let candidate = plan
                .candidates
                .iter()
                .find(|candidate| candidate.info.dlc_name.eq_ignore_ascii_case(&choice.dlc_name));
            let Some(candidate) = candidate else { continue };
            let target = self.storage.game(choice.game_id.unwrap_or(game_id))?;
            let copies = installed_copies(&target, &candidate.info.dlc_name);
            if !copies.is_empty() && !choice.replace {
                continue;
            }
            let replaceable: Vec<_> =
                copies.into_iter().filter(|(_, _, kind)| *kind != RootKind::Workshop).collect();
            let (replaced, enabled) = self.recycle(&target, &replaceable)?;
            let batch = batches.entry(target.id).or_insert_with(|| Batch::new(enabled));
            batch.replaced.extend(replaced);
            batch.candidates.push(candidate);
        }

        let archive = (request.keep_archive && plan.staging.is_some())
            .then(|| self.keep_archive(&plan.source))
            .transpose()?;
        let mut activity = None;
        for (target_id, batch) in batches {
            let target = self.storage.game(target_id)?;
            let mut folders = Vec::new();
            for candidate in &batch.candidates {
                let folder = free_path(&target.install_root().join(&candidate.info.dlc_name));
                match &plan.staging {
                    Some(_) => move_folder(&candidate.folder, &folder)?,
                    None => copy_folder(&candidate.folder, &folder)?,
                }
                folders.push(folder);
                let workshop_id = candidate.workshop_id();
                let source = match request.source {
                    Source::Manual if workshop_id.is_some() => Source::Workshop,
                    source => source,
                };
                self.storage.update_mod_meta(target.id, &candidate.info.dlc_name, |meta| {
                    meta.source = Some(source);
                    meta.workshop_id = workshop_id;
                    meta.installed_at = Some(now());
                    meta.version.clone_from(&request.version);
                    meta.needs = None;
                })?;
                if let Some((stored, size)) = &archive {
                    self.storage.add_archive(target.id, &candidate.info.dlc_name, stored, *size)?;
                }
                for id in workshop_id
                    .into_iter()
                    .chain(leading_id(&plan.source.file_name().unwrap_or_default().to_string_lossy()))
                {
                    self.storage.forget_waiting(id)?;
                }
            }

            let mut names = batch.enabled.clone();
            if request.turn_on {
                for candidate in &batch.candidates {
                    let name = &candidate.info.dlc_name;
                    if !names.iter().any(|known| known.eq_ignore_ascii_case(name)) {
                        names.push(name.clone());
                    }
                }
            }
            let backup = if names == modlist::read_enabled(&target)? {
                None
            } else {
                self.write_enabled(&target, &names)?
            };
            let mods = batch.candidates.iter().map(|candidate| candidate.info.title.clone()).collect();
            let undo = Undo::Install { folders, replaced: batch.replaced, mods: batch.enabled };
            let id = self.log(&target, Change::Installed { mods }, Some(undo), backup)?;
            if target_id == game_id || activity.is_none() {
                activity = Some(id);
            }
            // A failure leaves the mod installed; Checks then offers the patch and says why.
            match self.patch_for_epic(&target) {
                Ok(true) => drop(self.log(&target, Change::EpicPatched, None, None)?),
                Ok(false) => {}
                Err(error) => log::warn!("the Epic patch failed after an install: {error}"),
            }
        }

        let mut settings = self.storage.settings()?;
        settings.turn_on_after_install = request.turn_on;
        if plan.staging.is_some() {
            settings.keep_archives = request.keep_archive;
        }
        self.storage.save_settings(&settings)?;
        Ok(Outcome { library: self.library(game_id, false)?, activity_id: activity })
    }

    fn keep_archive(&self, source: &Path) -> Result<(PathBuf, u64)> {
        let name = source.file_name().unwrap_or_default().to_string_lossy();
        let stored = self.dirs.archives().join(self.unique_name(&name));
        fs::create_dir_all(self.dirs.archives()).map_err(Error::io("create", self.dirs.archives()))?;
        let size = fs::copy(source, &stored).map_err(Error::io("keep", source))?;
        Ok((stored, size))
    }

    /// The kept archive a mod was installed from, to run the install again.
    pub fn kept_archive(&self, game_id: i64, dlc_name: &str) -> Result<PathBuf> {
        self.storage
            .archives()?
            .into_iter()
            .find(|archive| {
                archive.game_id == Some(game_id)
                    && archive.dlc_name.eq_ignore_ascii_case(dlc_name)
                    && archive.stored.is_file()
            })
            .map(|archive| archive.stored)
            .ok_or_else(|| Error::NotFound("The archive this mod was installed from".into()))
    }
}

fn installed_copies(game: &Game, dlc_name: &str) -> Vec<(PathBuf, ModInfo, RootKind)> {
    library::mod_folders(&game.mod_roots)
        .into_iter()
        .filter_map(|(folder, kind)| Some((ModInfo::read(&folder).ok()?, folder, kind)))
        .filter(|(info, ..)| info.dlc_name.eq_ignore_ascii_case(dlc_name))
        .map(|(info, folder, kind)| (folder, info, kind))
        .collect()
}

/// DLC names a mod folder says it needs, the Highlander included when its config relies on it.
fn needs_of(folder: &Path, edition: Edition) -> Vec<String> {
    let found = library::read_folder(folder);
    let mut needs: Vec<String> = found
        .declarations
        .iter()
        .filter(|declared| found.is(&declared.subject))
        .flat_map(|declared| declared.required.clone())
        .collect();
    let highlander = highlander(edition);
    if found.uses_highlander
        && !found.is(highlander)
        && !needs.iter().any(|name| name.eq_ignore_ascii_case(highlander))
    {
        needs.push(highlander.to_owned());
    }
    needs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Bench;
    use crate::archive::tests::zip_of;
    use crate::library::WOTC_HIGHLANDER;

    fn request(plan: &InstallPlan, turn_on: bool) -> InstallRequest {
        InstallRequest {
            token: plan.token.clone(),
            mods: plan
                .mods
                .iter()
                .map(|planned| InstallChoice {
                    dlc_name: planned.dlc_name.clone(),
                    replace: true,
                    game_id: None,
                })
                .collect(),
            turn_on,
            keep_archive: true,
            source: Source::Manual,
            version: None,
        }
    }

    #[test]
    fn an_epic_install_keeps_a_highlander_it_could_not_patch_and_says_so() {
        let bench = Bench::epic(Edition::Wotc);
        let zip = zip_of(
            bench.fake.folder.path(),
            &[
                (
                    "X2WOTCCommunityHighlander/X2WOTCCommunityHighlander.XComMod",
                    "[mod]\nRequiresXPACK=true\n",
                ),
                ("X2WOTCCommunityHighlander/CookedPCConsole/Engine.upk", "not a package"),
                ("X2WOTCCommunityHighlander/CookedPCConsole/XComGame.upk", "not a package"),
            ],
        );
        let plan = bench.app.inspect_install(bench.game.id, &zip).unwrap();
        let outcome = bench.app.install(bench.game.id, &request(&plan, true)).unwrap();
        assert_eq!(outcome.library.mods.len(), 1);
        let unpatched = |library: &crate::app::Library| {
            library.findings.iter().any(|finding| finding.check == crate::checks::Check::EpicPatch)
        };
        assert!(unpatched(&outcome.library));
        assert!(bench.app.apply_fix(bench.game.id, crate::checks::Fix::EpicPatch).is_err());

        let steam = Bench::new(Edition::Wotc);
        let plan = steam.app.inspect_install(steam.game.id, &zip).unwrap();
        assert!(!unpatched(&steam.app.install(steam.game.id, &request(&plan, true)).unwrap().library));
    }

    #[test]
    fn a_ggnetwork_zip_installs_under_its_dlc_name_and_clears_the_waiting_row() {
        let bench = Bench::new(Edition::Wotc);
        bench.app.storage.add_waiting(1_134_256_495, "Highlander", "22 MB", None, true).unwrap();
        let zip = zip_of(
            bench.fake.folder.path(),
            &[
                (
                    "1134256495_highlander/X2WOTCCommunityHighlander.XComMod",
                    "[mod]\nTitle=Highlander\nRequiresXPACK=true\n",
                ),
                ("1134256495_highlander/Config/XComGame.ini", "[XComGame.CHHelpers]\n"),
            ],
        );

        let plan = bench.app.inspect_install(bench.game.id, &zip).unwrap();
        assert_eq!(plan.mods[0].archive_folder.as_deref(), Some("1134256495_highlander"));
        assert_eq!(plan.mods[0].workshop_id, Some(1_134_256_495));
        assert!(plan.mods[0].needs.is_empty() && plan.mods[0].installed.is_none());

        let outcome = bench.app.install(bench.game.id, &request(&plan, true)).unwrap();
        let installed = &outcome.library.mods[0];
        assert_eq!(installed.folder, bench.game.default_mods_dir().join(WOTC_HIGHLANDER));
        assert!(installed.enabled && installed.has_archive);
        assert_eq!(installed.source, Source::Workshop);
        assert!(bench.app.storage.waiting().unwrap().is_empty());
        assert!(!bench.app.dirs.staging().join(&plan.token).exists());
        assert!(bench.app.kept_archive(bench.game.id, WOTC_HIGHLANDER).unwrap().is_file());
    }

    #[test]
    fn replacing_recycles_the_old_copy_and_reports_what_a_mod_needs() {
        let bench = Bench::new(Edition::Wotc);
        let old = bench.fake.add_mod("Squad", "Title=Old Squad");
        fs::write(old.join("old.txt"), "old").unwrap();
        let zip = zip_of(
            bench.fake.folder.path(),
            &[
                ("Squad/Squad.XComMod", "[mod]\nTitle=New Squad\n"),
                ("Squad/Config/XComGame.ini", "[Squad CHModDependency]\n+RequiredMods=\"Lib\"\n"),
            ],
        );

        let plan = bench.app.inspect_install(bench.game.id, &zip).unwrap();
        assert_eq!(plan.mods[0].installed.as_deref(), Some("Old Squad"));
        assert_eq!(plan.mods[0].needs, ["Lib", WOTC_HIGHLANDER]);
        assert_eq!(plan.mods[0].archive_folder, None);

        let outcome = bench.app.install(bench.game.id, &request(&plan, false)).unwrap();
        assert_eq!(outcome.library.mods.len(), 1);
        assert_eq!(outcome.library.mods[0].title, "New Squad");
        assert!(!old.join("old.txt").exists() && !outcome.library.mods[0].enabled);
        assert_eq!(bench.app.storage.recycled().unwrap()[0].title, "Old Squad");
    }

    #[test]
    fn undoing_an_install_brings_back_the_copy_it_replaced() {
        let bench = Bench::new(Edition::Wotc);
        let old = bench.fake.add_mod("Squad", "Title=Old Squad");
        bench.app.set_enabled(bench.game.id, &[bench.key("Squad")], true).unwrap();
        let zip = zip_of(bench.fake.folder.path(), &[("Squad/Squad.XComMod", "[mod]\nTitle=New Squad\n")]);

        let plan = bench.app.inspect_install(bench.game.id, &zip).unwrap();
        let outcome = bench.app.install(bench.game.id, &request(&plan, false)).unwrap();
        assert_eq!(outcome.library.mods[0].title, "New Squad");
        assert!(outcome.library.mods[0].enabled, "a mod that was on stays on when it is replaced");

        let library = bench.app.undo(outcome.activity_id.unwrap()).unwrap().unwrap();
        assert_eq!(library.mods.len(), 1);
        assert_eq!(library.mods[0].title, "Old Squad");
        assert!(library.mods[0].enabled && old.is_dir());
    }

    #[test]
    fn a_folder_is_copied_and_an_archive_without_mods_is_refused() {
        let bench = Bench::new(Edition::Wotc);
        let source = bench.fake.folder.path().join("Downloaded");
        bench.fake.add_mod_in(&source, "Loose", "Loose", "Title=Loose");
        let plan = bench.app.inspect_install(bench.game.id, &source).unwrap();
        bench.app.install(bench.game.id, &request(&plan, true)).unwrap();
        assert!(source.join("Loose/Loose.XComMod").is_file());
        assert_eq!(bench.enabled(), ["Loose"]);

        let empty = zip_of(bench.fake.folder.path(), &[("readme.txt", "hi")]);
        assert!(matches!(bench.app.inspect_install(bench.game.id, &empty), Err(Error::NoMod)));
        assert!(fs::read_dir(bench.app.dirs.staging()).map_or(true, |mut entries| entries.next().is_none()));
    }
}
