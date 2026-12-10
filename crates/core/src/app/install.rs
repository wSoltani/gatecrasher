use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use super::{App, Event, InstallStep, Outcome};
use crate::archive::{self, Progress};
use crate::error::{Error, Result};
use crate::game::{Edition, Game, RootKind};
use crate::install::{
    Candidate, below, copy_file, copy_folder, find_mods, free_path, leading_id, move_folder,
};
use crate::library::{self, highlander};
use crate::modinfo::{self, ModInfo};
use crate::storage::{Change, Source, Undo, now};
use crate::texture_cache::{self, Checked};
use crate::{launch, modlist};

/// The folder beside a game's mods where an install unpacks, so the finished mod moves into
/// place at once and a stopped install leaves the game as it was.
pub(super) const STAGING: &str = ".gatecrasher-staging";

/// An archive or folder that was looked into and waits for the person's answer.
pub(super) struct Plan {
    source: PathBuf,
    /// The files that describe an archive's mods, unpacked on their own.
    peeked: Option<PathBuf>,
    candidates: Vec<Candidate>,
    stop: Arc<AtomicBool>,
    running: AtomicBool,
}

impl Plan {
    /// Where a mod sits inside the archive or folder.
    fn inside<'plan>(&'plan self, candidate: &'plan Candidate) -> &'plan Path {
        let root = self.peeked.as_deref().unwrap_or(&self.source);
        candidate.folder.strip_prefix(root).unwrap_or(&candidate.folder)
    }
}

/// A mod on its way into a game.
struct Arriving<'plan> {
    candidate: &'plan Candidate,
    target: Game,
    staged: PathBuf,
}

/// What staging an install leaves besides the unpacked mods.
struct Staged {
    /// The kept archive and its size.
    archive: Option<(PathBuf, u64)>,
    /// What a look at each arriving mod's packages found, in the order the mods arrive.
    textures: Vec<Option<Checked>>,
}

/// The mods of one install that go into the same game.
struct Batch<'plan> {
    arriving: Vec<(&'plan Arriving<'plan>, Option<Checked>)>,
    /// Recycle entries of the copies this install replaced.
    replaced: Vec<i64>,
    /// The mods that were on before the install touched anything.
    enabled: Vec<String>,
}

impl Batch<'_> {
    fn new(enabled: Vec<String>) -> Self {
        Self { arriving: Vec::new(), replaced: Vec::new(), enabled }
    }
}

/// Whether a file in an archive is needed to say what a mod is and what it requires.
fn describes_a_mod(file: &Path) -> bool {
    let named = |path: Option<&Path>, name: &str| {
        path.and_then(Path::file_name).is_some_and(|found| found.eq_ignore_ascii_case(name))
    };
    modinfo::is_descriptor(file) || (named(Some(file), "XComGame.ini") && named(file.parent(), "Config"))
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
        let peeked = (!source.is_dir()).then(|| self.dirs.staging().join(&token));
        let candidates = match &peeked {
            Some(folder) => peek(source, folder).inspect_err(|_| drop(fs::remove_dir_all(folder)))?,
            None => find_mods(source),
        };
        if candidates.is_empty() {
            if let Some(folder) = &peeked {
                let _ = fs::remove_dir_all(folder);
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
                        .filter(|name| peeked.is_some() && *name != info.dlc_name && *name != token),
                    installed: installed
                        .iter()
                        .find(|known| known.dlc_name.eq_ignore_ascii_case(&info.dlc_name))
                        .map(|known| known.title.clone()),
                    other_game: wotc_sibling.as_ref().filter(|_| info.requires_xpack).map(|other| other.id),
                    needs,
                }
            })
            .collect();
        let planned = InstallPlan {
            source_name: source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            token: token.clone(),
            mods,
        };
        let plan = Plan {
            source: source.to_owned(),
            peeked,
            candidates,
            stop: Arc::default(),
            running: AtomicBool::new(false),
        };
        self.plans().insert(token, Arc::new(plan));
        Ok(planned)
    }

    fn plans(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Plan>>> {
        self.plans.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn forget(&self, token: &str) {
        let plan = self.plans().remove(token);
        if let Some(peeked) = plan.as_ref().and_then(|plan| plan.peeked.as_ref()) {
            let _ = fs::remove_dir_all(peeked);
        }
    }

    /// Drops a plan that was never installed, or stops the install that is unpacking it.
    pub fn cancel_install(&self, token: &str) {
        let running = self.plans().get(token).map(|plan| {
            plan.stop.store(true, Ordering::Relaxed);
            plan.running.load(Ordering::Relaxed)
        });
        if running == Some(false) {
            self.forget(token);
        }
    }

    pub fn install(&self, game_id: i64, request: &InstallRequest) -> Result<Outcome> {
        let plan = self
            .plans()
            .get(&request.token)
            .filter(|plan| !plan.running.swap(true, Ordering::Relaxed))
            .cloned()
            .ok_or_else(|| Error::NotFound("That install".into()))?;
        let outcome = self.arriving(game_id, request, &plan).and_then(|arriving| {
            let outcome = self.run_install(game_id, request, &plan, &arriving);
            for token_folder in arriving.iter().filter_map(|each| each.staged.parent()) {
                let _ = fs::remove_dir_all(token_folder);
                let _ = token_folder.parent().map(fs::remove_dir);
            }
            outcome
        });
        self.forget(&request.token);
        outcome
    }

    /// The chosen mods and where each one is unpacked before it moves into its game.
    fn arriving<'plan>(
        &self,
        game_id: i64,
        request: &InstallRequest,
        plan: &'plan Plan,
    ) -> Result<Vec<Arriving<'plan>>> {
        let mut arriving = Vec::new();
        for choice in &request.mods {
            let candidate = plan
                .candidates
                .iter()
                .find(|candidate| candidate.info.dlc_name.eq_ignore_ascii_case(&choice.dlc_name));
            let Some(candidate) = candidate else { continue };
            let target = self.storage.game(choice.game_id.unwrap_or(game_id))?;
            if !choice.replace && !installed_copies(&target, &candidate.info.dlc_name).is_empty() {
                continue;
            }
            let staged =
                target.install_root().join(STAGING).join(&request.token).join(arriving.len().to_string());
            arriving.push(Arriving { candidate, target, staged });
        }
        Ok(arriving)
    }

    /// Counts one step of an install and tells the interface about it.
    fn step(&self, token: &str, plan: &Plan, step: InstallStep, total: u64) -> Arc<Progress> {
        let (app, token) = (self.me.clone(), token.to_owned());
        let tell = move |done: u64| {
            if let Some(app) = app.upgrade() {
                (app.emit)(Event::Install { token: token.clone(), step, done, total });
            }
        };
        tell(0);
        Progress::new(total, Arc::clone(&plan.stop), tell)
    }

    /// Unpacks the chosen mods beside their games and looks at where their packages expect the
    /// game's textures. Nothing the game reads has changed when this stops or fails.
    fn stage(&self, request: &InstallRequest, plan: &Plan, arriving: &[Arriving]) -> Result<Staged> {
        let total = arriving.iter().map(|each| each.candidate.size).sum();
        let kept = if plan.peeked.is_some() {
            let progress = self.step(&request.token, plan, InstallStep::Unpacking, total);
            let place = |file: &Path| {
                arriving.iter().find_map(|each| {
                    below(file, plan.inside(each.candidate)).map(|rest| each.staged.join(rest))
                })
            };
            archive::unpack(&plan.source, &place, &progress)?;
            request.keep_archive.then(|| self.keep_archive(&request.token, plan)).transpose()?
        } else {
            let progress = self.step(&request.token, plan, InstallStep::Copying, total);
            for each in arriving {
                copy_folder(&each.candidate.folder, &each.staged, &progress)?;
            }
            None
        };
        let textures = self.check_textures(request, plan, arriving)?;
        self.step(&request.token, plan, InstallStep::Finishing, 0);
        Ok(Staged { archive: kept, textures })
    }

    fn check_textures(
        &self,
        request: &InstallRequest,
        plan: &Plan,
        arriving: &[Arriving],
    ) -> Result<Vec<Option<Checked>>> {
        if !arriving.iter().any(|each| each.target.arranges_textures_anew()) {
            return Ok(vec![None; arriving.len()]);
        }
        let total = arriving.iter().map(|each| texture_cache::work(&each.staged)).sum();
        let progress = self.step(&request.token, plan, InstallStep::Checking, total);
        arriving.iter().map(|each| self.check_arriving(&each.target, &each.staged, &progress)).collect()
    }

    fn run_install(
        &self,
        game_id: i64,
        request: &InstallRequest,
        plan: &Plan,
        arriving: &[Arriving],
    ) -> Result<Outcome> {
        if launch::is_running() {
            return Err(Error::GameRunning);
        }
        let Staged { archive, textures } = self.stage(request, plan, arriving)?;
        let _writing = self.exclusive()?;

        let mut batches: HashMap<i64, Batch> = HashMap::new();
        for (each, textures) in arriving.iter().zip(textures) {
            let replaceable: Vec<_> = installed_copies(&each.target, &each.candidate.info.dlc_name)
                .into_iter()
                .filter(|(_, _, kind)| *kind != RootKind::Workshop)
                .collect();
            let (replaced, enabled) = self.recycle(&each.target, &replaceable)?;
            let batch = batches.entry(each.target.id).or_insert_with(|| Batch::new(enabled));
            batch.replaced.extend(replaced);
            batch.arriving.push((each, textures));
        }

        let mut activity = None;
        for (target_id, batch) in batches {
            let target = self.storage.game(target_id)?;
            let mut folders = Vec::new();
            for (each, textures) in &batch.arriving {
                let candidate = each.candidate;
                let folder = free_path(&target.install_root().join(&candidate.info.dlc_name));
                move_folder(&each.staged, &folder)?;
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
                    meta.textures.clone_from(textures);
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
                for (each, _) in &batch.arriving {
                    let name = &each.candidate.info.dlc_name;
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
            let mods = batch.arriving.iter().map(|(each, _)| each.candidate.info.title.clone()).collect();
            let undo = Undo::Install { folders, replaced: batch.replaced, mods: batch.enabled };
            let id = self.log(&target, Change::Installed { mods }, Some(undo), backup)?;
            if target_id == game_id || activity.is_none() {
                activity = Some(id);
            }
            // A failure leaves the mod installed; Checks then offers the patch and says why.
            match self.patch_for_epic(&target) {
                Ok(true) => {
                    self.log(&target, Change::EpicPatched, None, None)?;
                    self.textures.forget(target.id);
                }
                Ok(false) => {}
                Err(error) => log::warn!("the Epic patch failed after an install: {error}"),
            }
        }

        let mut settings = self.storage.settings()?;
        settings.turn_on_after_install = request.turn_on;
        if plan.peeked.is_some() {
            settings.keep_archives = request.keep_archive;
        }
        self.storage.save_settings(&settings)?;
        Ok(Outcome { library: self.library(game_id, false)?, activity_id: activity })
    }

    fn keep_archive(&self, token: &str, plan: &Plan) -> Result<(PathBuf, u64)> {
        let name = plan.source.file_name().unwrap_or_default().to_string_lossy();
        let stored = self.dirs.archives().join(self.unique_name(&name));
        let size = fs::metadata(&plan.source).map_err(Error::io("read", &plan.source))?.len();
        let progress = self.step(token, plan, InstallStep::KeepingArchive, size);
        copy_file(&plan.source, &stored, &progress).inspect_err(|_| drop(fs::remove_file(&stored)))?;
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

/// Unpacks the files that describe an archive's mods and finds the mods, sized from the
/// archive's own list.
fn peek(source: &Path, folder: &Path) -> Result<Vec<Candidate>> {
    let files = archive::files(source)?;
    let place = |file: &Path| describes_a_mod(file).then(|| folder.join(file));
    archive::unpack(source, &place, &Progress::silent())?;
    let mut candidates = find_mods(folder);
    for candidate in &mut candidates {
        let inside = candidate.folder.strip_prefix(folder).unwrap_or(Path::new(""));
        candidate.size =
            files.iter().filter(|file| below(&file.path, inside).is_some()).map(|file| file.size).sum();
    }
    Ok(candidates)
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
    use crate::archive::tests::{rar_of, seven_zip_of, zip_of};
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
    fn an_archive_is_opened_without_unpacking_it_and_unpacked_once_beside_the_mods() {
        let files = [
            ("Pack/Big/Big.XComMod", "[mod]\nTitle=Big\n"),
            ("Pack/Big/Config/XComGame.ini", "[Big]\n"),
            ("Pack/Big/Content/Big.upk", "a package nobody reads before the install"),
            ("Pack/readme.txt", "not part of the mod"),
        ];
        for build in [zip_of, seven_zip_of, rar_of] {
            let bench = Bench::new(Edition::Wotc);
            let archive = build(bench.fake.folder.path(), &files);

            let plan = bench.app.inspect_install(bench.game.id, &archive).unwrap();
            let peeked = bench.app.dirs.staging().join(&plan.token).join("Pack/Big");
            assert!(peeked.join("Big.XComMod").is_file() && peeked.join("Config/XComGame.ini").is_file());
            assert!(!peeked.join("Content").exists());
            let size: usize = files[..3].iter().map(|(_, text)| text.len()).sum();
            assert_eq!(plan.mods[0].size, size as u64);

            bench.app.install(bench.game.id, &request(&plan, true)).unwrap();
            let mods = bench.game.default_mods_dir();
            for (name, text) in &files[..3] {
                let installed = mods.join(name.strip_prefix("Pack/").unwrap());
                assert_eq!(fs::read_to_string(installed).unwrap(), *text, "{}", archive.display());
            }
            assert!(!mods.join("readme.txt").exists() && !mods.join(STAGING).exists());
            assert!(!bench.app.dirs.staging().join(&plan.token).exists());
        }
    }

    #[test]
    fn an_epic_install_looks_at_the_packages_before_the_mod_moves_in() {
        use crate::texture_cache::testing::{mod_package, write_game};
        let misplaced = |library: &crate::app::Library| {
            library.findings.iter().any(|finding| finding.check == crate::checks::Check::SteamTextures)
        };
        let source = |bench: &Bench| {
            let source = bench.fake.folder.path().join("incoming").join("Maps");
            fs::create_dir_all(source.join("CookedPCConsole")).unwrap();
            fs::write(source.join("Maps.XComMod"), "[mod]\nRequiresXPACK=true\n").unwrap();
            fs::write(source.join("CookedPCConsole/Map.umap"), mod_package(true)).unwrap();
            source
        };

        let bench = Bench::epic(Edition::Wotc);
        write_game(&bench.game.cooked_dir());
        let plan = bench.app.inspect_install(bench.game.id, &source(&bench)).unwrap();
        let outcome = bench.app.install(bench.game.id, &request(&plan, true)).unwrap();
        assert!(misplaced(&outcome.library));
        let installed = bench.game.default_mods_dir().join("Maps");
        let checked = bench.app.storage.mod_meta(bench.game.id).unwrap()["maps"].textures.clone().unwrap();
        assert_eq!(checked.misplaced, 1);
        assert_eq!(checked.stamp, texture_cache::stamp(&installed, &bench.game.cooked_dir()));
        assert_eq!(fs::read(installed.join("CookedPCConsole/Map.umap")).unwrap(), mod_package(true));

        let steam = Bench::new(Edition::Wotc);
        write_game(&steam.game.cooked_dir());
        let plan = steam.app.inspect_install(steam.game.id, &source(&steam)).unwrap();
        let outcome = steam.app.install(steam.game.id, &request(&plan, true)).unwrap();
        assert!(!misplaced(&outcome.library));
        assert!(steam.app.storage.mod_meta(steam.game.id).unwrap()["maps"].textures.is_none());
    }

    #[test]
    fn a_stopped_install_leaves_the_game_as_it_was() {
        let bench = Bench::new(Edition::Wotc);
        let old = bench.fake.add_mod("Squad", "Title=Old Squad");
        let zip = zip_of(bench.fake.folder.path(), &[("Squad/Squad.XComMod", "[mod]\nTitle=New Squad\n")]);

        let plan = bench.app.inspect_install(bench.game.id, &zip).unwrap();
        bench.app.plans()[&plan.token].stop.store(true, Ordering::Relaxed);
        let stopped = bench.app.install(bench.game.id, &request(&plan, true));
        assert!(matches!(stopped, Err(Error::Cancelled)));
        assert_eq!(bench.library().mods[0].title, "Old Squad");
        assert!(old.is_dir() && bench.app.storage.recycled().unwrap().is_empty());
        assert!(bench.app.kept_archive(bench.game.id, "Squad").is_err());
        assert!(!bench.game.default_mods_dir().join(STAGING).exists());
        assert!(bench.app.plans().is_empty());

        let plan = bench.app.inspect_install(bench.game.id, &zip).unwrap();
        bench.app.cancel_install(&plan.token);
        assert!(!bench.app.dirs.staging().join(&plan.token).exists());
        assert!(matches!(bench.app.install(bench.game.id, &request(&plan, true)), Err(Error::NotFound(_))));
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
