//! Feral Interactive's Mac port. XCOM 2 and War of the Chosen are two apps, `XCOM 2.app` and
//! `XCOM 2 WotC.app`, in the game's Steam folder, and each keeps its settings in its own folder
//! in Application Support.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use walkdir::WalkDir;

use crate::game::Edition;

/// How deep in the game folder the data folders are looked for, app bundles included.
const DATA_DEPTH: usize = 5;

pub fn app(edition: Edition) -> &'static str {
    match edition {
        Edition::Base => "XCOM 2.app",
        Edition::Wotc => "XCOM 2 WotC.app",
    }
}

fn support_folder(edition: Edition) -> &'static str {
    match edition {
        Edition::Base => "XCOM 2",
        Edition::Wotc => "XCOM 2 WotC",
    }
}

/// `my games` in the edition's own folder in Application Support, as Steam Cloud names it.
pub fn my_games(edition: Edition) -> Option<PathBuf> {
    Some(my_games_in(&dirs::data_dir()?, edition))
}

pub fn my_games_in(app_support: &Path, edition: Edition) -> PathBuf {
    app_support
        .join("Feral Interactive")
        .join(support_folder(edition))
        .join("VFS")
        .join("Local")
        .join("my games")
}

fn named(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|file| file.eq_ignore_ascii_case(name))
}

fn has_child(folder: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).find(|path| named(path, name))
}

fn mentions_wotc(path: &Path) -> bool {
    let text = path.to_string_lossy().to_lowercase().replace([' ', '-', '_'], "");
    text.contains("wotc") || text.contains("warofthechosen")
}

/// The folders that hold an `xcomgame` folder with the game's mod settings.
fn data_dirs(root: &Path) -> Vec<PathBuf> {
    WalkDir::new(root)
        .max_depth(DATA_DEPTH)
        .into_iter()
        .flatten()
        .filter(|entry| entry.file_type().is_dir() && named(entry.path(), "xcomgame"))
        .filter(|entry| {
            has_child(entry.path(), "config")
                .is_some_and(|config| has_child(&config, "defaultmodoptions.ini").is_some())
        })
        .filter_map(|entry| entry.path().parent().map(Path::to_owned))
        .collect()
}

/// The folder that holds an edition's `xcomgame` folder. Feral only documents the base game's,
/// `XCOM2Data`, so War of the Chosen's is the one whose path names it.
pub fn data_dir(root: &Path, edition: Edition) -> Option<PathBuf> {
    static FOUND: OnceLock<Mutex<HashMap<(PathBuf, Edition), PathBuf>>> = OnceLock::new();
    let found = FOUND.get_or_init(Mutex::default);
    let key = (root.to_owned(), edition);
    if let Some(folder) = found.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&key) {
        return Some(folder.clone());
    }
    let folder = data_dirs(root)
        .into_iter()
        .filter(|folder| {
            mentions_wotc(folder.strip_prefix(root).unwrap_or(folder)) == (edition == Edition::Wotc)
        })
        .min_by_key(|folder| folder.components().count())?;
    found.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(key, folder.clone());
    Some(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(root: &Path, relative: &str) {
        let config = root.join(relative).join("xcomgame").join("config");
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("defaultmodoptions.ini"), "[Engine.XComModOptions]\n").unwrap();
    }

    #[test]
    fn finds_each_editions_data_folder() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("XCOM 2");
        data(&root, "XCOM2Data");
        data(&root, "XCOM 2 WotC.app/Contents/Resources/XCOM2WotCData");
        fs::create_dir_all(root.join("Other/xcomgame")).unwrap();

        assert_eq!(data_dir(&root, Edition::Base), Some(root.join("XCOM2Data")));
        assert_eq!(
            data_dir(&root, Edition::Wotc),
            Some(root.join("XCOM 2 WotC.app/Contents/Resources/XCOM2WotCData"))
        );
        assert_eq!(data_dir(&folder.path().join("Empty"), Edition::Wotc), None);
    }

    #[test]
    fn settings_live_in_application_support() {
        assert_eq!(
            my_games_in(Path::new("/Users/me/Library/Application Support"), Edition::Wotc),
            Path::new(
                "/Users/me/Library/Application Support/Feral Interactive/XCOM 2 WotC/VFS/Local/my games"
            )
        );
    }
}
