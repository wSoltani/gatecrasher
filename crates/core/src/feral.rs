//! Feral Interactive's Mac port. XCOM 2 and War of the Chosen are two apps, `XCOM 2.app` and
//! `XCOM 2 WotC.app`, in the game's Steam folder, and each keeps its settings in its own folder
//! in Application Support.

use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::error::{Error, Result};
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

fn holds_mod_options(xcomgame: &Path) -> bool {
    has_child(xcomgame, "config").is_some_and(|config| has_child(&config, "defaultmodoptions.ini").is_some())
}

/// The folders that hold an `xcomgame` folder with the game's mod settings.
fn data_dirs(root: &Path) -> Vec<PathBuf> {
    WalkDir::new(root)
        .max_depth(DATA_DEPTH)
        .into_iter()
        .flatten()
        .filter(|entry| entry.file_type().is_dir() && named(entry.path(), "xcomgame"))
        .filter(|entry| holds_mod_options(entry.path()))
        .filter_map(|entry| entry.path().parent().map(Path::to_owned))
        .collect()
}

/// Looks for the folder that holds an edition's `xcomgame` folder. Feral only documents the base
/// game's, `XCOM2Data`, so War of the Chosen's is the one whose path names it. Finding none
/// means the person has to choose it.
pub fn find_data_dir(root: &Path, edition: Edition) -> Option<PathBuf> {
    data_dirs(root)
        .into_iter()
        .filter(|folder| {
            mentions_wotc(folder.strip_prefix(root).unwrap_or(folder)) == (edition == Edition::Wotc)
        })
        .min_by_key(|folder| folder.components().count())
}

/// Accepts a chosen `xcomgame` folder, or the folder that holds it, and returns the latter.
pub fn check_data_dir(picked: &Path) -> Result<PathBuf> {
    if named(picked, "xcomgame") && holds_mod_options(picked) {
        return picked.parent().map(Path::to_owned).ok_or_else(|| not_data(picked));
    }
    match has_child(picked, "xcomgame") {
        Some(xcomgame) if holds_mod_options(&xcomgame) => Ok(picked.to_owned()),
        _ => Err(not_data(picked)),
    }
}

fn not_data(picked: &Path) -> Error {
    Error::Invalid(format!(
        "{} isn't a game data folder. Choose the xcomgame folder that has config/defaultmodoptions.ini in it.",
        picked.display()
    ))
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

        assert_eq!(find_data_dir(&root, Edition::Base), Some(root.join("XCOM2Data")));
        assert_eq!(
            find_data_dir(&root, Edition::Wotc),
            Some(root.join("XCOM 2 WotC.app/Contents/Resources/XCOM2WotCData"))
        );
        assert_eq!(find_data_dir(&folder.path().join("Empty"), Edition::Wotc), None);
    }

    #[test]
    fn a_chosen_data_folder_is_the_one_holding_xcomgame() {
        let folder = tempfile::tempdir().unwrap();
        let data_folder = folder.path().join("Data");
        data(folder.path(), "Data");

        assert_eq!(check_data_dir(&data_folder).unwrap(), data_folder);
        assert_eq!(check_data_dir(&data_folder.join("xcomgame")).unwrap(), data_folder);
        assert!(check_data_dir(folder.path()).is_err());
        assert!(check_data_dir(&data_folder.join("xcomgame/config")).is_err());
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
