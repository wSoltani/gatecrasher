//! Gatecrasher's own data, kept in SQLite under the app's data folder and never in a game folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::game::{Edition, Game, LaunchMethod, ModRoot, RootKind, Store, WriteMethod};
use crate::texture_cache::Checked;
use crate::workshop::Needed;

const SCHEMA: &str = "
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE games (
    id INTEGER PRIMARY KEY,
    store TEXT NOT NULL,
    edition TEXT NOT NULL,
    root TEXT NOT NULL,
    config_dir TEXT NOT NULL,
    write_method TEXT NOT NULL DEFAULT 'user',
    launch_method TEXT NOT NULL DEFAULT 'direct',
    launch_options TEXT NOT NULL DEFAULT '{}',
    crash TEXT,
    data_dir TEXT,
    UNIQUE (root, edition)
);
CREATE TABLE mod_roots (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    path TEXT NOT NULL,
    kind TEXT NOT NULL,
    PRIMARY KEY (game_id, path)
) WITHOUT ROWID;
CREATE TABLE mods (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    dlc_name TEXT NOT NULL COLLATE NOCASE,
    meta TEXT NOT NULL,
    PRIMARY KEY (game_id, dlc_name)
) WITHOUT ROWID;
CREATE TABLE profiles (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    mods TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    used_at INTEGER
);
CREATE TABLE ignored_findings (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    finding TEXT NOT NULL,
    PRIMARY KEY (game_id, finding)
) WITHOUT ROWID;
CREATE TABLE activity (
    id INTEGER PRIMARY KEY,
    game_id INTEGER REFERENCES games (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    change TEXT NOT NULL,
    undo TEXT,
    undone INTEGER NOT NULL DEFAULT 0,
    backup_id INTEGER
);
CREATE TABLE waiting (
    workshop_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    size TEXT NOT NULL,
    url TEXT,
    added_at INTEGER NOT NULL,
    opened_at INTEGER
);
CREATE TABLE backups (
    id INTEGER PRIMARY KEY,
    game_id INTEGER REFERENCES games (id) ON DELETE SET NULL,
    original TEXT NOT NULL,
    stored TEXT NOT NULL,
    at INTEGER NOT NULL,
    pristine INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE recycle (
    id INTEGER PRIMARY KEY,
    game_id INTEGER REFERENCES games (id) ON DELETE SET NULL,
    dlc_name TEXT NOT NULL,
    title TEXT NOT NULL,
    original TEXT NOT NULL,
    stored TEXT NOT NULL,
    size INTEGER NOT NULL,
    removed_at INTEGER NOT NULL
);
CREATE TABLE archives (
    id INTEGER PRIMARY KEY,
    game_id INTEGER REFERENCES games (id) ON DELETE SET NULL,
    dlc_name TEXT NOT NULL COLLATE NOCASE,
    stored TEXT NOT NULL,
    size INTEGER NOT NULL,
    kept_at INTEGER NOT NULL
);
";

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    Stable,
    Beta,
}

impl Channel {
    /// A pre-release build follows the beta channel, so it keeps getting the betas after it.
    pub fn for_version(version: &str) -> Self {
        if version.contains('-') { Self::Beta } else { Self::Stable }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub channel: Channel,
    pub check_updates_on_start: bool,
    pub backups_to_keep: u32,
    pub setup_done: bool,
    pub active_game: Option<i64>,
    pub turn_on_after_install: bool,
    pub keep_archives: bool,
    pub send_usage_data: bool,
    /// Whether the person has been shown what a usage report holds; nothing is sent before.
    pub usage_data_shown: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            channel: Channel::for_version(env!("CARGO_PKG_VERSION")),
            check_updates_on_start: true,
            backups_to_keep: 20,
            setup_done: false,
            active_game: None,
            turn_on_after_install: true,
            keep_archives: true,
            send_usage_data: true,
            usage_data_shown: false,
        }
    }
}

/// What Gatecrasher remembers about the usage reports it has sent.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UsageState {
    /// Random, made once on this PC; empty until then.
    pub install_id: String,
    /// The day of the last report, counted from 1970 in UTC.
    pub reported_on: Option<i64>,
    pub turned_off_sent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Workshop,
    Nexus,
    GitHub,
    #[default]
    Manual,
    /// Lives in Steam's Workshop folder; Steam installs and removes it.
    Steam,
}

/// What Gatecrasher remembers about a mod beyond what its folder says.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModMeta {
    pub source: Option<Source>,
    pub workshop_id: Option<u64>,
    pub version: Option<String>,
    pub installed_at: Option<i64>,
    pub tags: Vec<String>,
    /// The user's own text in place of the description in the mod's .XComMod file.
    pub description: Option<String>,
    pub broken: bool,
    /// What the mod's Workshop page says it needs; `None` until the page has been read.
    pub needs: Option<Vec<Needed>>,
    /// The Workshop item whose page `needs` was read from.
    pub needs_of: Option<u64>,
    /// Whether the mod's cooked packages expect the game's textures where this game keeps
    /// them; `None` until they have been looked at.
    pub textures: Option<Checked>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: i64,
    pub game_id: i64,
    pub name: String,
    pub mods: Vec<String>,
    pub active: bool,
    pub created_at: i64,
    pub used_at: Option<i64>,
}

/// Something the app did, worded by the interface from these parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    Installed {
        mods: Vec<String>,
    },
    Removed {
        mods: Vec<String>,
    },
    Restored {
        mods: Vec<String>,
    },
    TurnedOn {
        mods: Vec<String>,
    },
    TurnedOff {
        mods: Vec<String>,
    },
    ProfileSwitched {
        from: String,
        to: String,
    },
    ProfileDeleted {
        name: String,
    },
    ProfileImported {
        name: String,
    },
    FlagAdded {
        mods: Vec<String>,
    },
    DuplicateResolved {
        kept: String,
    },
    ConfigSaved {
        file: String,
        title: String,
    },
    ConfigRestored {
        file: String,
        title: String,
    },
    BackupRestored {
        file: String,
    },
    Downloaded {
        name: String,
    },
    /// The Community Highlander was patched for the Epic build.
    EpicPatched,
    /// The game's settings folder was moved aside for the game to make anew.
    SettingsReset,
    /// Mods were given the places this game keeps its textures at.
    TexturesPatched {
        mods: Vec<String>,
    },
    RecycleEmptied {
        mods: usize,
        bytes: u64,
    },
}

/// How to reverse a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Undo {
    /// Write this enabled list back.
    Enabled {
        mods: Vec<String>,
    },
    /// Make this profile active again.
    Profile {
        profile_id: i64,
    },
    /// Take the installed folders out again, bring back what they replaced and write this enabled list.
    Install {
        folders: Vec<PathBuf>,
        replaced: Vec<i64>,
        mods: Vec<String>,
    },
    /// Bring removed mods back and write this enabled list.
    Removal {
        recycled: Vec<i64>,
        mods: Vec<String>,
    },
    ProfileDeletion {
        name: String,
        mods: Vec<String>,
    },
    Flag {
        folders: Vec<PathBuf>,
    },
    /// Put this settings folder back and write this enabled list.
    Settings {
        backup: PathBuf,
        mods: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: i64,
    pub game_id: Option<i64>,
    pub at: i64,
    pub change: Change,
    pub can_undo: bool,
    pub undone: bool,
    pub backup_id: Option<i64>,
    #[serde(skip)]
    pub undo: Option<Undo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub workshop_id: u64,
    pub name: String,
    pub size: String,
    pub url: Option<String>,
    pub added_at: i64,
    pub opened_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: i64,
    pub game_id: Option<i64>,
    pub original: PathBuf,
    pub stored: PathBuf,
    pub at: i64,
    pub pristine: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recycled {
    pub id: i64,
    pub game_id: Option<i64>,
    pub dlc_name: String,
    pub title: String,
    pub original: PathBuf,
    pub stored: PathBuf,
    pub size: u64,
    pub removed_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptArchive {
    pub id: i64,
    pub game_id: Option<i64>,
    pub dlc_name: String,
    pub stored: PathBuf,
    pub size: u64,
    pub kept_at: i64,
}

pub struct Storage {
    connection: Mutex<Connection>,
}

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("plain data serialises")
}

fn from_json<T: DeserializeOwned + Default>(text: &str) -> T {
    serde_json::from_str(text).unwrap_or_default()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn column<T>(row: &Row<'_>, index: usize, parse: fn(&str) -> Option<T>) -> rusqlite::Result<T> {
    let stored: String = row.get(index)?;
    parse(&stored).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, stored.into())
    })
}

impl Storage {
    pub fn open(file: &Path) -> Result<Self> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(Error::io("create", folder))?;
        }
        Self::prepare(Connection::open(file)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(connection: Connection) -> Result<Self> {
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        match version {
            0 => connection.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version = 3; COMMIT;"))?,
            1 => connection.execute_batch(
                "BEGIN; ALTER TABLE games ADD COLUMN data_dir TEXT; PRAGMA user_version = 3; COMMIT;",
            )?,
            // Mac games were set to write a file that the switches in Feral's window override.
            2 => connection.execute_batch(
                "BEGIN; UPDATE games SET write_method = 'user' WHERE data_dir IS NOT NULL; \
                 PRAGMA user_version = 3; COMMIT;",
            )?,
            _ => {}
        }
        Ok(Self { connection: Mutex::new(connection) })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.connection.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    // Settings

    pub fn settings(&self) -> Result<Settings> {
        let stored: Option<String> = self
            .db()
            .query_row("SELECT value FROM settings WHERE key = 'settings'", [], |row| row.get(0))
            .optional()?;
        Ok(stored.map(|stored| from_json(&stored)).unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.db().execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('settings', ?1)",
            [json(settings)],
        )?;
        Ok(())
    }

    pub fn usage(&self) -> Result<UsageState> {
        let stored: Option<String> = self
            .db()
            .query_row("SELECT value FROM settings WHERE key = 'usage'", [], |row| row.get(0))
            .optional()?;
        Ok(stored.map(|stored| from_json(&stored)).unwrap_or_default())
    }

    pub fn save_usage(&self, usage: &UsageState) -> Result<()> {
        self.db()
            .execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('usage', ?1)", [json(usage)])?;
        Ok(())
    }

    /// The search for a problem mod in progress for a game, as JSON.
    pub fn search(&self, game_id: i64) -> Result<Option<String>> {
        Ok(self
            .db()
            .query_row("SELECT value FROM settings WHERE key = ?1", [format!("search:{game_id}")], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set_search(&self, game_id: i64, search: Option<&str>) -> Result<()> {
        let key = format!("search:{game_id}");
        match search {
            Some(search) => self.db().execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
                params![key, search],
            )?,
            None => self.db().execute("DELETE FROM settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    // Games

    pub fn games(&self) -> Result<Vec<Game>> {
        let db = self.db();
        let mut roots: HashMap<i64, Vec<ModRoot>> = HashMap::new();
        let mut statement =
            db.prepare("SELECT game_id, path, kind FROM mod_roots ORDER BY game_id, position")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                ModRoot { path: row.get::<_, String>(1)?.into(), kind: column(row, 2, RootKind::parse)? },
            ))
        })?;
        for row in rows {
            let (game_id, root) = row?;
            roots.entry(game_id).or_default().push(root);
        }
        let mut statement = db.prepare(
            "SELECT id, store, edition, root, config_dir, write_method, launch_method, launch_options, data_dir
             FROM games ORDER BY root, edition",
        )?;
        let games = statement
            .query_map([], |row| {
                let id = row.get(0)?;
                let config_dir: PathBuf = row.get::<_, String>(4)?.into();
                Ok(Game {
                    id,
                    store: column(row, 1, Store::parse)?,
                    edition: column(row, 2, Edition::parse)?,
                    root: row.get::<_, String>(3)?.into(),
                    prefix: crate::wine::prefix_of(&config_dir),
                    config_dir,
                    write_method: column(row, 5, WriteMethod::parse)?,
                    launch_method: column(row, 6, LaunchMethod::parse)?,
                    launch_options: from_json(&row.get::<_, String>(7)?),
                    data_dir: row.get::<_, Option<String>>(8)?.map(PathBuf::from),
                    mod_roots: roots.remove(&id).unwrap_or_default(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(games)
    }

    pub fn game(&self, id: i64) -> Result<Game> {
        self.games()?
            .into_iter()
            .find(|game| game.id == id)
            .ok_or_else(|| Error::NotFound("That game".into()))
    }

    /// Adds a game, or returns the one already stored for this folder and edition.
    pub fn add_game(
        &self,
        store: Store,
        edition: Edition,
        root: &Path,
        config_dir: &Path,
        mod_roots: &[ModRoot],
    ) -> Result<Game> {
        let existing: Option<i64> = self
            .db()
            .query_row(
                "SELECT id FROM games WHERE root = ?1 AND edition = ?2",
                params![text(root), edition.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            return self.game(id);
        }
        let id = {
            let db = self.db();
            db.execute(
                "INSERT INTO games (store, edition, root, config_dir, launch_options) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![store.as_str(), edition.as_str(), text(root), text(config_dir), json(&crate::game::LaunchOptions::default())],
            )?;
            db.last_insert_rowid()
        };
        let mut game = self.game(id)?;
        game.mod_roots = mod_roots.to_vec();
        self.save_game(&game)?;
        Ok(game)
    }

    pub fn save_game(&self, game: &Game) -> Result<()> {
        let mut db = self.db();
        let transaction = db.transaction()?;
        transaction.execute(
            "UPDATE games SET config_dir = ?2, write_method = ?3, launch_method = ?4, launch_options = ?5, data_dir = ?6
             WHERE id = ?1",
            params![
                game.id,
                text(&game.config_dir),
                game.write_method.as_str(),
                game.launch_method.as_str(),
                json(&game.launch_options),
                game.data_dir.as_deref().map(text)
            ],
        )?;
        transaction.execute("DELETE FROM mod_roots WHERE game_id = ?1", [game.id])?;
        for (position, root) in game.mod_roots.iter().enumerate() {
            transaction.execute(
                "INSERT OR IGNORE INTO mod_roots (game_id, position, path, kind) VALUES (?1, ?2, ?3, ?4)",
                params![game.id, position as i64, text(&root.path), root.kind.as_str()],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn remove_game(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM games WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn crash(&self, game_id: i64) -> Result<Option<String>> {
        Ok(self
            .db()
            .query_row("SELECT crash FROM games WHERE id = ?1", [game_id], |row| row.get(0))
            .optional()?
            .flatten())
    }

    pub fn set_crash(&self, game_id: i64, crash: Option<&str>) -> Result<()> {
        self.db().execute("UPDATE games SET crash = ?2 WHERE id = ?1", params![game_id, crash])?;
        Ok(())
    }

    // Mod metadata

    /// Metadata by lower-cased DLC name.
    pub fn mod_meta(&self, game_id: i64) -> Result<HashMap<String, ModMeta>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT dlc_name, meta FROM mods WHERE game_id = ?1")?;
        let rows = statement.query_map([game_id], |row| {
            Ok((row.get::<_, String>(0)?.to_lowercase(), from_json::<ModMeta>(&row.get::<_, String>(1)?)))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn update_mod_meta(
        &self,
        game_id: i64,
        dlc_name: &str,
        update: impl FnOnce(&mut ModMeta),
    ) -> Result<()> {
        let db = self.db();
        let stored: Option<String> = db
            .query_row(
                "SELECT meta FROM mods WHERE game_id = ?1 AND dlc_name = ?2",
                params![game_id, dlc_name],
                |row| row.get(0),
            )
            .optional()?;
        let mut meta: ModMeta = stored.map(|stored| from_json(&stored)).unwrap_or_default();
        update(&mut meta);
        db.execute(
            "INSERT OR REPLACE INTO mods (game_id, dlc_name, meta) VALUES (?1, ?2, ?3)",
            params![game_id, dlc_name, json(&meta)],
        )?;
        Ok(())
    }

    // Profiles

    pub fn profiles(&self, game_id: i64) -> Result<Vec<Profile>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT id, game_id, name, mods, active, created_at, used_at FROM profiles
             WHERE game_id = ?1 ORDER BY active DESC, name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([game_id], |row| {
            Ok(Profile {
                id: row.get(0)?,
                game_id: row.get(1)?,
                name: row.get(2)?,
                mods: from_json(&row.get::<_, String>(3)?),
                active: row.get(4)?,
                created_at: row.get(5)?,
                used_at: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn profile(&self, id: i64) -> Result<Profile> {
        let game_id: i64 = self
            .db()
            .query_row("SELECT game_id FROM profiles WHERE id = ?1", [id], |row| row.get(0))
            .optional()?
            .ok_or_else(|| Error::NotFound("That profile".into()))?;
        Ok(self
            .profiles(game_id)?
            .into_iter()
            .find(|profile| profile.id == id)
            .expect("profile was just found"))
    }

    pub fn active_profile(&self, game_id: i64) -> Result<Option<Profile>> {
        Ok(self.profiles(game_id)?.into_iter().find(|profile| profile.active))
    }

    pub fn add_profile(&self, game_id: i64, name: &str, mods: &[String]) -> Result<Profile> {
        let id = {
            let db = self.db();
            db.execute(
                "INSERT INTO profiles (game_id, name, mods, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![game_id, name, json(&mods), now()],
            )?;
            db.last_insert_rowid()
        };
        self.profile(id)
    }

    pub fn rename_profile(&self, id: i64, name: &str) -> Result<()> {
        self.db().execute("UPDATE profiles SET name = ?2 WHERE id = ?1", params![id, name])?;
        Ok(())
    }

    pub fn set_profile_mods(&self, id: i64, mods: &[String]) -> Result<()> {
        self.db().execute("UPDATE profiles SET mods = ?2 WHERE id = ?1", params![id, json(&mods)])?;
        Ok(())
    }

    pub fn activate_profile(&self, game_id: i64, id: i64) -> Result<()> {
        self.db().execute(
            "UPDATE profiles SET active = (id = ?2), used_at = CASE WHEN id = ?2 OR active THEN ?3 ELSE used_at END
             WHERE game_id = ?1",
            params![game_id, id, now()],
        )?;
        Ok(())
    }

    pub fn delete_profile(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM profiles WHERE id = ?1", [id])?;
        Ok(())
    }

    // Ignored findings

    pub fn ignored_findings(&self, game_id: i64) -> Result<Vec<String>> {
        let db = self.db();
        let mut statement = db.prepare("SELECT finding FROM ignored_findings WHERE game_id = ?1")?;
        let rows = statement.query_map([game_id], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_finding_ignored(&self, game_id: i64, finding: &str, ignored: bool) -> Result<()> {
        let sql = if ignored {
            "INSERT OR IGNORE INTO ignored_findings (game_id, finding) VALUES (?1, ?2)"
        } else {
            "DELETE FROM ignored_findings WHERE game_id = ?1 AND finding = ?2"
        };
        self.db().execute(sql, params![game_id, finding])?;
        Ok(())
    }

    // Activity

    pub fn log(
        &self,
        game_id: Option<i64>,
        change: &Change,
        undo: Option<&Undo>,
        backup_id: Option<i64>,
    ) -> Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO activity (game_id, at, change, undo, backup_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![game_id, now(), json(change), undo.map(json), backup_id],
        )?;
        Ok(db.last_insert_rowid())
    }

    /// Newest first, `limit` entries older than `before`.
    pub fn activity(&self, before: Option<i64>, limit: u32) -> Result<Vec<Activity>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT id, game_id, at, change, undo, undone, backup_id FROM activity
             WHERE id < ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![before.unwrap_or(i64::MAX), limit], Self::activity_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().flatten().collect())
    }

    pub fn activity_entry(&self, id: i64) -> Result<Activity> {
        self.db()
            .query_row(
                "SELECT id, game_id, at, change, undo, undone, backup_id FROM activity WHERE id = ?1",
                [id],
                Self::activity_row,
            )
            .optional()?
            .flatten()
            .ok_or_else(|| Error::NotFound("That activity entry".into()))
    }

    fn activity_row(row: &Row<'_>) -> rusqlite::Result<Option<Activity>> {
        let Ok(change) = serde_json::from_str(&row.get::<_, String>(3)?) else { return Ok(None) };
        let undo: Option<Undo> =
            row.get::<_, Option<String>>(4)?.and_then(|undo| serde_json::from_str(&undo).ok());
        let undone: bool = row.get(5)?;
        Ok(Some(Activity {
            id: row.get(0)?,
            game_id: row.get(1)?,
            at: row.get(2)?,
            change,
            can_undo: undo.is_some() && !undone,
            undone,
            backup_id: row.get(6)?,
            undo,
        }))
    }

    pub fn mark_undone(&self, id: i64) -> Result<()> {
        self.db().execute("UPDATE activity SET undone = 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    // Workshop waiting list

    pub fn waiting(&self) -> Result<Vec<Waiting>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT workshop_id, name, size, url, added_at, opened_at FROM waiting ORDER BY added_at DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Waiting {
                workshop_id: row.get::<_, i64>(0)? as u64,
                name: row.get(1)?,
                size: row.get(2)?,
                url: row.get(3)?,
                added_at: row.get(4)?,
                opened_at: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_waiting(
        &self,
        workshop_id: u64,
        name: &str,
        size: &str,
        url: Option<&str>,
        opened: bool,
    ) -> Result<()> {
        self.db().execute(
            "INSERT INTO waiting (workshop_id, name, size, url, added_at, opened_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (workshop_id) DO UPDATE SET
                name = excluded.name, size = excluded.size, url = COALESCE(excluded.url, url),
                opened_at = COALESCE(excluded.opened_at, opened_at)",
            params![workshop_id as i64, name, size, url, now(), opened.then(now)],
        )?;
        Ok(())
    }

    pub fn forget_waiting(&self, workshop_id: u64) -> Result<bool> {
        Ok(self.db().execute("DELETE FROM waiting WHERE workshop_id = ?1", [workshop_id as i64])? > 0)
    }

    // Backups

    pub fn add_backup(
        &self,
        game_id: Option<i64>,
        original: &Path,
        stored: &Path,
        pristine: bool,
    ) -> Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO backups (game_id, original, stored, at, pristine) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![game_id, text(original), text(stored), now(), pristine],
        )?;
        Ok(db.last_insert_rowid())
    }

    pub fn backups(&self) -> Result<Vec<Backup>> {
        let db = self.db();
        let mut statement =
            db.prepare("SELECT id, game_id, original, stored, at, pristine FROM backups ORDER BY id DESC")?;
        let rows = statement.query_map([], |row| {
            Ok(Backup {
                id: row.get(0)?,
                game_id: row.get(1)?,
                original: row.get::<_, String>(2)?.into(),
                stored: row.get::<_, String>(3)?.into(),
                at: row.get(4)?,
                pristine: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete_backup(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM backups WHERE id = ?1", [id])?;
        Ok(())
    }

    // Recycle area

    pub fn add_recycled(&self, item: &Recycled) -> Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO recycle (game_id, dlc_name, title, original, stored, size, removed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.game_id,
                item.dlc_name,
                item.title,
                text(&item.original),
                text(&item.stored),
                item.size as i64,
                now()
            ],
        )?;
        Ok(db.last_insert_rowid())
    }

    pub fn recycled(&self) -> Result<Vec<Recycled>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT id, game_id, dlc_name, title, original, stored, size, removed_at FROM recycle ORDER BY id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Recycled {
                id: row.get(0)?,
                game_id: row.get(1)?,
                dlc_name: row.get(2)?,
                title: row.get(3)?,
                original: row.get::<_, String>(4)?.into(),
                stored: row.get::<_, String>(5)?.into(),
                size: row.get::<_, i64>(6)? as u64,
                removed_at: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete_recycled(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM recycle WHERE id = ?1", [id])?;
        Ok(())
    }

    // Kept archives

    pub fn add_archive(&self, game_id: i64, dlc_name: &str, stored: &Path, size: u64) -> Result<()> {
        self.db().execute(
            "INSERT INTO archives (game_id, dlc_name, stored, size, kept_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![game_id, dlc_name, text(stored), size as i64, now()],
        )?;
        Ok(())
    }

    pub fn archives(&self) -> Result<Vec<KeptArchive>> {
        let db = self.db();
        let mut statement =
            db.prepare("SELECT id, game_id, dlc_name, stored, size, kept_at FROM archives ORDER BY id DESC")?;
        let rows = statement.query_map([], |row| {
            Ok(KeptArchive {
                id: row.get(0)?,
                game_id: row.get(1)?,
                dlc_name: row.get(2)?,
                stored: row.get::<_, String>(3)?.into(),
                size: row.get::<_, i64>(4)? as u64,
                kept_at: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete_archive(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM archives WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage_with_game() -> (Storage, Game) {
        let storage = Storage::in_memory().unwrap();
        let roots = [ModRoot { path: "C:/Game/XComGame/Mods".into(), kind: RootKind::Default }];
        let game = storage
            .add_game(Store::Epic, Edition::Wotc, Path::new("C:/Game"), Path::new("C:/Docs/Config"), &roots)
            .unwrap();
        (storage, game)
    }

    #[test]
    fn settings_start_with_defaults_and_persist() {
        let storage = Storage::in_memory().unwrap();
        let mut settings = storage.settings().unwrap();
        assert_eq!(settings, Settings::default());
        settings.theme = Theme::Light;
        settings.active_game = Some(3);
        storage.save_settings(&settings).unwrap();
        assert_eq!(storage.settings().unwrap(), settings);
    }

    #[test]
    fn a_first_version_database_gains_the_data_folder() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(&format!(
                "{SCHEMA} ALTER TABLE games DROP COLUMN data_dir; PRAGMA user_version = 1;"
            ))
            .unwrap();
        let storage = Storage::prepare(connection).unwrap();
        let mut game = storage
            .add_game(Store::Steam, Edition::Wotc, Path::new("/Game"), Path::new("/Docs"), &[])
            .unwrap();
        assert_eq!(game.data_dir, None);

        game.data_dir = Some("/Game/Data".into());
        storage.save_game(&game).unwrap();
        assert_eq!(storage.game(game.id).unwrap().data_dir, Some("/Game/Data".into()));
    }

    #[test]
    fn a_mac_game_moves_to_the_file_the_games_own_switches_use() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(&format!("{SCHEMA} PRAGMA user_version = 2;")).unwrap();
        connection
            .execute_batch(
                "INSERT INTO games (store, edition, root, config_dir, write_method, data_dir) \
                 VALUES ('steam', 'wotc', '/Mac', '/Docs', 'default', '/Mac/Data'), \
                        ('steam', 'wotc', '/Windows', '/Docs', 'default', NULL);",
            )
            .unwrap();
        let games = Storage::prepare(connection).unwrap().games().unwrap();
        let method =
            |root: &str| games.iter().find(|game| game.root == Path::new(root)).unwrap().write_method;
        assert_eq!(method("/Mac"), WriteMethod::User);
        assert_eq!(method("/Windows"), WriteMethod::Default);
    }

    #[test]
    fn a_pre_release_follows_the_beta_channel() {
        assert_eq!(Channel::for_version("1.0.0-beta.1"), Channel::Beta);
        assert_eq!(Channel::for_version("1.0.0"), Channel::Stable);
    }

    #[test]
    fn a_game_is_stored_once_per_folder_and_edition() {
        let (storage, game) = storage_with_game();
        assert_eq!(game.mod_roots.len(), 1);
        assert_eq!(game.launch_options.flags, ["-review", "-noRedScreens"]);
        let again =
            storage.add_game(Store::Epic, Edition::Wotc, Path::new("C:/Game"), Path::new("x"), &[]).unwrap();
        assert_eq!(again, game);

        let mut changed = game.clone();
        changed.write_method = WriteMethod::Default;
        changed.mod_roots.push(ModRoot { path: "D:/Mods".into(), kind: RootKind::Custom });
        storage.save_game(&changed).unwrap();
        assert_eq!(storage.game(game.id).unwrap(), changed);
    }

    #[test]
    fn one_profile_is_active_at_a_time() {
        let (storage, game) = storage_with_game();
        let first = storage.add_profile(game.id, "Default", &["A".into()]).unwrap();
        let second = storage.add_profile(game.id, "Squad Alpha", &[]).unwrap();
        storage.activate_profile(game.id, first.id).unwrap();
        storage.activate_profile(game.id, second.id).unwrap();
        let active = storage.active_profile(game.id).unwrap().unwrap();
        assert_eq!(active.id, second.id);
        assert!(storage.profile(first.id).unwrap().used_at.is_some());
    }

    #[test]
    fn activity_keeps_undo_until_it_is_used() {
        let (storage, game) = storage_with_game();
        let change = Change::TurnedOff { mods: vec!["Mod A".into()] };
        let id = storage
            .log(Some(game.id), &change, Some(&Undo::Enabled { mods: vec!["A".into()] }), None)
            .unwrap();
        storage.log(None, &Change::Downloaded { name: "Highlander".into() }, None, None).unwrap();

        let entries = storage.activity(None, 10).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries[1].can_undo && !entries[0].can_undo);
        storage.mark_undone(id).unwrap();
        assert!(!storage.activity_entry(id).unwrap().can_undo);
        assert_eq!(storage.activity(Some(id), 10).unwrap().len(), 0);
    }

    #[test]
    fn mod_meta_is_keyed_without_case_and_waiting_rows_update() {
        let (storage, game) = storage_with_game();
        storage.update_mod_meta(game.id, "MyMod", |meta| meta.source = Some(Source::Workshop)).unwrap();
        storage.update_mod_meta(game.id, "mymod", |meta| meta.broken = true).unwrap();
        let meta = storage.mod_meta(game.id).unwrap();
        assert_eq!(
            meta["mymod"],
            ModMeta { source: Some(Source::Workshop), broken: true, ..ModMeta::default() }
        );

        storage.add_waiting(42, "Mod", "1 MB", None, false).unwrap();
        storage.add_waiting(42, "Mod", "1 MB", Some("https://ouo.io/x"), true).unwrap();
        let waiting = storage.waiting().unwrap();
        assert_eq!(waiting.len(), 1);
        assert!(waiting[0].opened_at.is_some() && waiting[0].url.is_some());
        assert!(storage.forget_waiting(42).unwrap());
    }
}
