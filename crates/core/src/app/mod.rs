//! The operations the interface calls. Each one is a whole step a person takes:
//! it checks, writes, records the change for Activity and returns what to show next.

mod files;
mod fixes;
mod games;
mod get;
mod install;
mod mods;
mod play;
mod profiles;
mod textures;
mod usage;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

use serde::Serialize;

pub use self::files::{BackupEntry, ConfigFile, StorageSummary};
pub use self::games::{Folders, RootStatus, WriteTest, WriteTests};
pub use self::get::{CoreModStatus, Lookup};
pub use self::install::{InstallChoice, InstallPlan, InstallRequest, PlannedMod};
pub use self::mods::{Library, Outcome, ProfileRef};
pub use self::play::PlayState;
pub use self::profiles::{ProfileFile, ProfileFileMod};
use crate::error::{Error, Result};
use crate::game::{self, Game, Store};
use crate::library::SizeCache;
use crate::storage::{Change, Settings, Storage, Undo, now};
use crate::usage::Sender;
use crate::{launch, launcher_list, modlist};

/// News the interface hears about without asking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    #[serde(rename_all = "camelCase")]
    Game { game_id: i64, state: GameState },
    /// Something about a game's mods changed without the interface asking.
    #[serde(rename_all = "camelCase")]
    Library { game_id: i64 },
    /// How far one step of an install has got.
    #[serde(rename_all = "camelCase")]
    Install { token: String, step: InstallStep, done: u64, total: u64 },
    /// How far the patching of one mod's packages has got.
    #[serde(rename_all = "camelCase")]
    Patch { key: String, done: u64, total: u64 },
    #[serde(rename_all = "camelCase")]
    Download { id: u64, name: String, received: u64, total: Option<u64>, state: DownloadState },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallStep {
    Unpacking,
    Copying,
    KeepingArchive,
    /// Looking at where the mods' packages expect the game's textures.
    Checking,
    /// The files are beside the game's mods; from here on the install can't be stopped.
    Finishing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GameState {
    Starting,
    Running,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum DownloadState {
    Running,
    #[serde(rename_all = "camelCase")]
    Done {
        path: PathBuf,
        version: String,
    },
    Failed {
        message: String,
    },
    Cancelled,
}

/// Where Gatecrasher keeps its own files.
#[derive(Debug, Clone)]
pub struct DataDirs {
    root: PathBuf,
}

impl DataDirs {
    pub fn database(&self) -> PathBuf {
        self.root.join("gatecrasher.db")
    }

    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn recycle(&self) -> PathBuf {
        self.root.join("recycle")
    }

    pub fn archives(&self) -> PathBuf {
        self.root.join("archives")
    }

    pub fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }

    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }
}

pub struct App {
    /// The app itself, for background work that outlives the call that started it.
    me: Weak<App>,
    storage: Storage,
    dirs: DataDirs,
    /// Where the game's own launcher keeps its ticked mods.
    launcher_list: Option<PathBuf>,
    emit: Box<dyn Fn(Event) + Send + Sync>,
    /// Held by every operation that changes game files, so two never interleave.
    writes: Mutex<()>,
    sizes: SizeCache,
    plans: Mutex<HashMap<String, Arc<install::Plan>>>,
    downloads: Mutex<HashMap<u64, Arc<AtomicBool>>>,
    counter: AtomicU64,
    watching: AtomicBool,
    needs: get::NeedsReader,
    textures: textures::Looks,
    http: OnceLock<reqwest::blocking::Client>,
    /// Sends a usage message; `None` posts it to Gatecrasher's server.
    send_usage: Option<Sender>,
    /// Held while a usage message is decided on and sent, so none goes out twice.
    reporting: Mutex<()>,
}

impl App {
    pub fn open(data_dir: &Path, emit: impl Fn(Event) + Send + Sync + 'static) -> Result<Arc<Self>> {
        Self::open_with(data_dir, launcher_list::file(), Some(crate::workshop::required_items), None, emit)
    }

    fn open_with(
        data_dir: &Path,
        launcher_list: Option<PathBuf>,
        read_page: Option<get::ReadPage>,
        send_usage: Option<Sender>,
        emit: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Arc<Self>> {
        let dirs = DataDirs { root: data_dir.to_owned() };
        let storage = Storage::open(&dirs.database())?;
        let _ = fs::remove_dir_all(dirs.staging());
        for game in storage.games().unwrap_or_default() {
            let _ = fs::remove_dir_all(game.install_root().join(install::STAGING));
        }
        let app = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            storage,
            dirs,
            launcher_list,
            emit: Box::new(emit),
            writes: Mutex::default(),
            sizes: SizeCache::default(),
            plans: Mutex::default(),
            downloads: Mutex::default(),
            counter: AtomicU64::new(1),
            watching: AtomicBool::new(false),
            needs: get::NeedsReader::new(read_page),
            textures: textures::Looks::default(),
            http: OnceLock::new(),
            send_usage,
            reporting: Mutex::default(),
        });
        app.correct_config_dirs(&game::my_games())?;
        app.usage_state()?;
        Ok(app)
    }

    pub fn dirs(&self) -> &DataDirs {
        &self.dirs
    }

    pub fn settings(&self) -> Result<Settings> {
        self.storage.settings()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.storage.save_settings(settings)
    }

    fn next_id(&self) -> u64 {
        self.counter.fetch_add(1, Ordering::Relaxed)
    }

    /// A name no earlier run has used, for files and folders in the data folder.
    fn unique_name(&self, name: &str) -> String {
        format!("{:x}{:02x}-{name}", now(), self.next_id() % 256)
    }

    fn http(&self) -> Result<&reqwest::blocking::Client> {
        if let Some(client) = self.http.get() {
            return Ok(client);
        }
        let client = crate::workshop::client()?;
        Ok(self.http.get_or_init(|| client))
    }

    /// Takes the write lock, refusing while the game runs: it reads its ini files at start
    /// and rewrites them at exit.
    fn exclusive(&self) -> Result<MutexGuard<'_, ()>> {
        let guard = self.writes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if launch::is_running() { Err(Error::GameRunning) } else { Ok(guard) }
    }

    /// Copies a file into the backups folder before it is changed.
    fn back_up(&self, game_id: Option<i64>, file: &Path, pristine: bool) -> Result<Option<i64>> {
        if !file.is_file() {
            return Ok(None);
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let stored = self.dirs.backups().join(self.unique_name(&name));
        fs::create_dir_all(self.dirs.backups()).map_err(Error::io("create", self.dirs.backups()))?;
        fs::copy(file, &stored).map_err(Error::io("back up", file))?;
        let id = self.storage.add_backup(game_id, file, &stored, pristine)?;

        let keep = self.storage.settings()?.backups_to_keep.max(1) as usize;
        let older =
            self.storage.backups()?.into_iter().filter(|backup| backup.original == file && !backup.pristine);
        for backup in older.skip(keep) {
            let _ = fs::remove_file(&backup.stored);
            self.storage.delete_backup(backup.id)?;
        }
        Ok(Some(id))
    }

    /// Writes the enabled list and what goes with it. The caller holds the write lock.
    fn write_enabled(&self, game: &Game, names: &[String]) -> Result<Option<i64>> {
        if self.search(game.id)?.is_some() {
            return Err(Error::Invalid(
                "Gatecrasher is looking for a problem mod. Put your mods back before changing them.".into(),
            ));
        }
        let backup = self.back_up(Some(game.id), &game.mod_options(), false)?;
        modlist::write_enabled(game, names)?;
        self.tick_in_launcher(game, names)?;
        self.update_engine_ini(game)?;
        if let Some(profile) = self.storage.active_profile(game.id)? {
            self.storage.set_profile_mods(profile.id, names)?;
        }
        Ok(backup)
    }

    /// Epic starts the game through the game's own launcher, which turns on what is ticked there.
    fn tick_in_launcher(&self, game: &Game, names: &[String]) -> Result<()> {
        match self.launcher_list_file(game) {
            Some(file) if game.store == Store::Epic => launcher_list::write(&file, game.edition, names),
            _ => Ok(()),
        }
    }

    /// Where the game's own launcher keeps its ticks for this copy: in its Wine prefix on Linux.
    fn launcher_list_file(&self, game: &Game) -> Option<PathBuf> {
        match &game.prefix {
            Some(prefix) => Some(launcher_list::file_in(&crate::wine::app_data(prefix))),
            None => self.launcher_list.clone(),
        }
    }

    fn update_engine_ini(&self, game: &Game) -> Result<()> {
        if let Some(engine) = modlist::engine_update(game)? {
            self.back_up(Some(game.id), &game.user_engine_ini(), false)?;
            engine.write(&game.user_engine_ini())?;
        }
        Ok(())
    }

    fn log(&self, game: &Game, change: Change, undo: Option<Undo>, backup: Option<i64>) -> Result<i64> {
        self.storage.log(Some(game.id), &change, undo.as_ref(), backup)
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use std::sync::Arc;

    use super::*;
    use crate::game::{Edition, RootKind, Store};
    use crate::library::fixtures::FakeGame;
    use crate::usage::Message;

    pub struct Bench {
        pub fake: FakeGame,
        pub app: Arc<App>,
        pub game: Game,
        /// The usage messages the app has sent.
        pub sent: Arc<Mutex<Vec<Message>>>,
        /// Makes sending a usage message fail, as without a connection.
        pub offline: Arc<AtomicBool>,
    }

    impl Bench {
        pub fn new(edition: Edition) -> Self {
            Self::of(FakeGame::new(edition))
        }

        /// A game installed by the Epic Games launcher.
        pub fn epic(edition: Edition) -> Self {
            let mut fake = FakeGame::new(edition);
            fake.game.store = Store::Epic;
            Self::of(fake)
        }

        /// A Windows copy that runs in a Wine prefix on Linux.
        pub fn in_prefix(store: Store, edition: Edition) -> Self {
            let mut fake = FakeGame::new(edition);
            let prefix = fake.folder.path().join("pfx");
            let my_games = crate::wine::my_games(&prefix);
            fs::create_dir_all(&my_games).unwrap();
            fake.game.store = store;
            fake.game.config_dir = edition.user_config_dir(store, &my_games);
            fs::create_dir_all(&fake.game.config_dir).unwrap();
            let bench = Self::of(fake);
            assert_eq!(bench.game.prefix, Some(prefix));
            bench
        }

        /// A game whose mods have their Workshop pages read by `read_page`.
        pub fn reading_pages(edition: Edition, read_page: get::ReadPage) -> Self {
            Self::with(FakeGame::new(edition), Some(read_page))
        }

        fn of(fake: FakeGame) -> Self {
            Self::with(fake, None)
        }

        fn with(fake: FakeGame, read_page: Option<get::ReadPage>) -> Self {
            let edition = fake.game.edition;
            let launcher_list = fake.folder.path().join("launcher").join("mod_data.xml");
            let data = fake.folder.path().join("data");
            let sent = Arc::<Mutex<Vec<Message>>>::default();
            let offline = Arc::new(AtomicBool::new(false));
            let send: Sender = {
                let (sent, offline) = (Arc::clone(&sent), Arc::clone(&offline));
                Box::new(move |message| {
                    if offline.load(Ordering::Relaxed) {
                        return Err(Error::Network("offline".into()));
                    }
                    sent.lock().unwrap().push(message.clone());
                    Ok(())
                })
            };
            let app = App::open_with(&data, Some(launcher_list), read_page, Some(send), |_| {}).unwrap();
            let game = app
                .storage
                .add_game(
                    fake.game.store,
                    edition,
                    &fake.game.root,
                    &fake.game.config_dir,
                    &fake.game.mod_roots,
                )
                .unwrap();
            assert_eq!(game.mod_roots[0].kind, RootKind::Default);
            Self { fake, app, game, sent, offline }
        }

        pub fn library(&self) -> Library {
            self.app.library(self.game.id, true).unwrap()
        }

        pub fn key(&self, dlc_name: &str) -> String {
            self.game.default_mods_dir().join(dlc_name).to_string_lossy().into_owned()
        }

        pub fn enabled(&self) -> Vec<String> {
            crate::modlist::read_enabled(&self.game).unwrap()
        }

        /// What the game's own launcher has ticked, as its file says it.
        pub fn ticked_in_launcher(&self) -> Option<String> {
            fs::read_to_string(self.app.launcher_list_file(&self.game)?).ok()
        }
    }
}
