use std::collections::HashSet;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::{App, DownloadState, Event};
use crate::epic_patch;
use crate::error::{Error, Result};
use crate::game::{Game, RootKind};
use crate::github::{self, CORE_MODS, CoreMod, Release};
use crate::library::{self, ALIEN_HUNTERS_HIGHLANDER, WOTC_HIGHLANDER};
use crate::modinfo::ModInfo;
use crate::storage::{Change, Waiting};
use crate::workshop::{self, Item, Needed, Problem};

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

const PAGE_PAUSE: Duration = Duration::from_secs(1);
const RETRY_AFTER: Duration = Duration::from_secs(300);
/// How many pages are read between two refreshes of the list.
const NEWS_EVERY: usize = 20;

/// This many failing pages in a row mean that Steam is down.
const FAILURES_IN_A_ROW: usize = 5;

/// Reads what a Workshop page lists under "Required items", or `None` when that page fails.
pub(super) type ReadPage = fn(&reqwest::blocking::Client, u64) -> Result<Option<Vec<Needed>>>;

/// Keeps the reading of Workshop pages to one run at a time, and off for a while after a failure.
pub(super) struct NeedsReader {
    /// `None` leaves the pages unread.
    read: Option<ReadPage>,
    reading: AtomicBool,
    failed_at: Mutex<Option<Instant>>,
    /// Items whose pages failed, left alone until Gatecrasher starts again.
    skipped: Mutex<HashSet<u64>>,
}

impl NeedsReader {
    pub(super) fn new(read: Option<ReadPage>) -> Self {
        Self { read, reading: AtomicBool::new(false), failed_at: Mutex::default(), skipped: Mutex::default() }
    }

    fn failed_at(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.failed_at.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn skipped(&self) -> std::sync::MutexGuard<'_, HashSet<u64>> {
        self.skipped.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn start(&self) -> Option<ReadPage> {
        let resting = self.failed_at().is_some_and(|failed| failed.elapsed() < RETRY_AFTER);
        self.read.filter(|_| !resting && !self.reading.swap(true, Ordering::SeqCst))
    }

    fn finish(&self, failed: bool) {
        *self.failed_at() = failed.then(Instant::now);
        self.reading.store(false, Ordering::SeqCst);
    }
}

impl App {
    /// Reads in the background, once per mod, what the Workshop pages of `mods` list under
    /// "Required items". `Event::Library` says when there is more to show.
    pub(super) fn read_workshop_needs(&self, game_id: i64, mods: &[library::Mod]) {
        let unread: Vec<(String, u64)> = mods
            .iter()
            .filter(|found| found.needs.is_none() && found.error.is_none())
            .filter_map(|found| Some((found.dlc_name.clone(), found.workshop_id?)))
            .filter(|(_, workshop_id)| !self.needs.skipped().contains(workshop_id))
            .collect();
        if unread.is_empty() {
            return;
        }
        let (Some(app), Some(read)) = (self.me.upgrade(), self.needs.start()) else { return };
        thread::spawn(move || {
            let outcome = app.store_workshop_needs(game_id, &unread, read);
            if let Err(error) = &outcome {
                log::warn!("could not read a Workshop page: {error}");
            }
            app.needs.finish(outcome.is_err());
        });
    }

    fn store_workshop_needs(&self, game_id: i64, unread: &[(String, u64)], read: ReadPage) -> Result<()> {
        let client = self.http()?;
        let mut untold = 0;
        let mut failures = Vec::new();
        let mut outcome = Ok(());
        for (index, (dlc_name, workshop_id)) in unread.iter().enumerate() {
            if index > 0 {
                thread::sleep(PAGE_PAUSE);
            }
            let needs = match read(client, *workshop_id) {
                Ok(Some(needs)) => needs,
                Ok(None) if failures.len() + 1 == FAILURES_IN_A_ROW => {
                    failures.clear();
                    outcome = Err(Error::Network("Steam's Workshop pages keep failing".into()));
                    break;
                }
                Ok(None) => {
                    failures.push(*workshop_id);
                    continue;
                }
                Err(error) => {
                    outcome = Err(error);
                    break;
                }
            };
            self.needs.skipped().extend(failures.drain(..));
            outcome = self.storage.update_mod_meta(game_id, dlc_name, |meta| {
                meta.needs = Some(needs);
                meta.needs_of = Some(*workshop_id);
            });
            if outcome.is_err() {
                break;
            }
            untold += 1;
            if untold == NEWS_EVERY {
                (self.emit)(Event::Library { game_id });
                untold = 0;
            }
        }
        self.needs.skipped().extend(failures);
        if untold > 0 {
            (self.emit)(Event::Library { game_id });
        }
        outcome
    }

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
    use std::thread;
    use std::time::{Duration, Instant};

    use crate::app::testing::Bench;
    use crate::error::{Error, Result};
    use crate::game::Edition;
    use crate::workshop::{Item, Needed};

    fn library_page(_: &reqwest::blocking::Client, workshop_id: u64) -> Result<Option<Vec<Needed>>> {
        Ok(Some(vec![Needed { workshop_id: workshop_id + 1, title: "Library".into() }]))
    }

    fn failing_page(client: &reqwest::blocking::Client, workshop_id: u64) -> Result<Option<Vec<Needed>>> {
        if workshop_id == 1 { Ok(None) } else { library_page(client, workshop_id) }
    }

    #[test]
    fn a_failing_page_does_not_hold_up_the_others() {
        let bench = Bench::new(Edition::Wotc);
        let unread = [("Broken".to_owned(), 1), ("Fine".to_owned(), 41)];
        bench.app.store_workshop_needs(bench.game.id, &unread, failing_page).unwrap();
        let meta = bench.app.storage.mod_meta(bench.game.id).unwrap();
        assert!(!meta.contains_key("broken"));
        assert_eq!(meta["fine"].needs_of, Some(41));
        assert_eq!(*bench.app.needs.skipped(), [1].into());
    }

    #[test]
    fn a_workshop_page_is_read_after_any_step_that_lists_the_mods() {
        let bench = Bench::reading_pages(Edition::Wotc, library_page);
        bench.fake.add_mod("A", "publishedFileId=41\r\nRequiresXPACK=true");

        let listed = bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap().library;
        assert_eq!(listed.mods[0].needs, None, "the page is read in the background");

        let waited = Instant::now();
        let needs = loop {
            let needs = bench
                .app
                .storage
                .mod_meta(bench.game.id)
                .unwrap()
                .get("a")
                .and_then(|meta| meta.needs.clone());
            if needs.is_some() || waited.elapsed() > Duration::from_secs(10) {
                break needs;
            }
            thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(needs, Some(vec![Needed { workshop_id: 42, title: "Library".into() }]));
    }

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
