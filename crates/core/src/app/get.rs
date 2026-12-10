use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use serde::Serialize;

use super::{App, DownloadState, Event};
use crate::epic_patch;
use crate::error::{Error, Result};
use crate::game::{Game, RootKind};
use crate::github::{self, CORE_MODS, CoreMod, Release};
use crate::library::{self, ALIEN_HUNTERS_HIGHLANDER, WOTC_HIGHLANDER};
use crate::modinfo::ModInfo;
use crate::storage::{Change, Waiting};
use crate::workshop::{self, Item, Problem};

/// The answer for one line of the Workshop link field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lookup {
    pub workshop_id: u64,
    pub item: Option<Item>,
    pub problem: Option<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreModStatus {
    #[serde(flatten)]
    pub core: CoreMod,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub latest: Option<Release>,
    pub update_available: bool,
    /// Set when GitHub couldn't be checked.
    pub error: Option<String>,
}

impl App {
    /// Looks up every link or ID in the field, one per line. A line that is neither fails the whole
    /// request, so the field can show it while keeping the text.
    pub fn workshop_lookup(&self, input: &str) -> Result<Vec<Lookup>> {
        let mut ids: Vec<u64> = Vec::new();
        for entry in input.lines().map(str::trim).filter(|entry| !entry.is_empty()) {
            let id = workshop::parse_id(entry).ok_or_else(|| Error::BadLink(entry.to_owned()))?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Err(Error::BadLink(String::new()));
        }
        ids.into_iter().map(|id| self.workshop_item(id)).collect()
    }

    /// Asks GGNetwork about one item again, while it is being prepared.
    pub fn workshop_item(&self, workshop_id: u64) -> Result<Lookup> {
        match workshop::lookup(self.http()?, workshop_id) {
            Ok(item) => Ok(Lookup { workshop_id, item: Some(item), problem: None }),
            Err(Error::Workshop(problem)) => Ok(Lookup { workshop_id, item: None, problem: Some(problem) }),
            Err(error) => Err(error),
        }
    }

    pub fn waiting(&self) -> Result<Vec<Waiting>> {
        self.storage.waiting()
    }

    /// Remembers a looked-up mod until its zip is imported. `opened` marks that its page was opened.
    pub fn add_waiting(&self, item: &Item, opened: bool) -> Result<Vec<Waiting>> {
        self.storage.add_waiting(item.workshop_id, &item.name, &item.size, item.url.as_deref(), opened)?;
        self.storage.waiting()
    }

    pub fn forget_waiting(&self, workshop_id: u64) -> Result<Vec<Waiting>> {
        self.storage.forget_waiting(workshop_id)?;
        self.storage.waiting()
    }

    pub fn core_mods(&self, game_id: i64) -> Result<Vec<CoreModStatus>> {
        let game = self.storage.game(game_id)?;
        let meta = self.storage.mod_meta(game_id)?;
        let installed: Vec<library::Mod> = library::mod_folders(&game.mod_roots)
            .iter()
            .filter(|(folder, _)| {
                ModInfo::read(folder).is_ok_and(|info| {
                    CORE_MODS.iter().any(|core| core.dlc_name.eq_ignore_ascii_case(&info.dlc_name))
                })
            })
            .map(|(folder, _)| library::read_folder(folder))
            .collect();
        let client = self.http()?;
        let alien_hunters = game.has_alien_hunters();
        Ok(CORE_MODS
            .iter()
            .filter(|core| core.edition == game.edition)
            .filter_map(|core| {
                let copy = installed.iter().find(|found| found.is(core.dlc_name));
                if core.dlc_name == ALIEN_HUNTERS_HIGHLANDER && !alien_hunters && copy.is_none() {
                    return None;
                }
                let installed_version = meta
                    .get(&core.dlc_name.to_lowercase())
                    .and_then(|meta| meta.version.clone())
                    .or_else(|| copy.and_then(|copy| copy.version.clone()));
                let (latest, error) = match github::latest_release(client, core) {
                    Ok(release) => (Some(release), None),
                    Err(error) => (None, Some(error.to_string())),
                };
                let update_available = match (&latest, &installed_version) {
                    (Some(latest), Some(installed)) => github::is_newer(&latest.version, installed),
                    _ => false,
                };
                Some(CoreModStatus {
                    core: *core,
                    installed: copy.is_some(),
                    installed_version,
                    latest,
                    update_available,
                    error,
                })
            })
            .collect())
    }

    /// Patches every Highlander of an Epic game that the Epic build can't load yet. Returns
    /// whether any folder changed.
    pub(super) fn patch_for_epic(&self, game: &Game) -> Result<bool> {
        if !game.needs_epic_patch() {
            return Ok(false);
        }
        let unpatched: Vec<_> = library::mod_folders(&game.mod_roots)
            .into_iter()
            .filter(|(folder, kind)| {
                *kind != RootKind::Workshop
                    && ModInfo::read(folder)
                        .is_ok_and(|info| info.dlc_name.eq_ignore_ascii_case(WOTC_HIGHLANDER))
                    && !epic_patch::is_patched(folder)
            })
            .collect();
        for (folder, _) in &unpatched {
            epic_patch::patch(&game.cooked_dir(), folder)?;
        }
        Ok(!unpatched.is_empty())
    }

    /// Downloads a core mod's latest release in the background. Progress and the finished
    /// file arrive as `Event::Download`; the returned id cancels it.
    pub fn download_core_mod(self: &Arc<Self>, dlc_name: &str) -> Result<u64> {
        let core = *CORE_MODS
            .iter()
            .find(|core| core.dlc_name.eq_ignore_ascii_case(dlc_name))
            .ok_or_else(|| Error::NotFound(format!("A core mod named {dlc_name}")))?;
        let id = self.next_id();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.downloads
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(id, Arc::clone(&cancelled));

        let app = Arc::clone(self);
        thread::spawn(move || {
            let report = |received, total, state| {
                (app.emit)(Event::Download { id, name: core.name.to_owned(), received, total, state });
            };
            report(0, None, DownloadState::Running);
            let state = match app.fetch_core_mod(&core, &cancelled, |received, total| {
                report(received, total, DownloadState::Running)
            }) {
                Ok(state) => state,
                Err(Error::Cancelled) => DownloadState::Cancelled,
                Err(error) => DownloadState::Failed { message: error.to_string() },
            };
            app.downloads.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&id);
            report(0, None, state);
        });
        Ok(id)
    }

    fn fetch_core_mod(
        &self,
        core: &CoreMod,
        cancelled: &AtomicBool,
        progress: impl FnMut(u64, Option<u64>),
    ) -> Result<DownloadState> {
        let client = self.http()?;
        let release = github::latest_release(client, core)?;
        fs::create_dir_all(self.dirs.downloads()).map_err(Error::io("create", self.dirs.downloads()))?;
        let path = self.dirs.downloads().join(&release.asset_name);
        github::download(client, &release.url, &path, cancelled, progress)?;
        self.storage.log(
            None,
            &Change::Downloaded { name: format!("{} {}", core.name, release.version) },
            None,
            None,
        )?;
        Ok(DownloadState::Done { path, version: release.version })
    }

    pub fn cancel_download(&self, id: u64) {
        if let Some(cancelled) =
            self.downloads.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&id)
        {
            cancelled.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Bench;
    use crate::error::Error;
    use crate::game::Edition;
    use crate::workshop::Item;

    #[test]
    fn a_bad_line_fails_the_lookup_before_anything_is_sent() {
        let bench = Bench::new(Edition::Wotc);
        let error = bench.app.workshop_lookup("1134256495\nnot a link\n").unwrap_err();
        assert!(matches!(error, Error::BadLink(entry) if entry == "not a link"));
        assert!(matches!(bench.app.workshop_lookup("  \n"), Err(Error::BadLink(_))));
    }

    #[test]
    fn the_waiting_list_keeps_and_forgets_items() {
        let bench = Bench::new(Edition::Wotc);
        let item = Item {
            workshop_id: 7,
            name: "Mod".into(),
            size: "1 MB".into(),
            image: None,
            url: Some("https://ouo.io/x".into()),
            queue_position: None,
        };
        assert_eq!(bench.app.add_waiting(&item, true).unwrap().len(), 1);
        assert!(bench.app.forget_waiting(7).unwrap().is_empty());
    }
}
