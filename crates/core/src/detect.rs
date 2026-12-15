//! Finds XCOM 2 installs from Steam, Epic and GOG, or from a folder the user picks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::game::{EPIC_APP_NAME, Edition, STEAM_APP_ID, Store, WOTC_FOLDER};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundInstall {
    pub store: Store,
    pub root: PathBuf,
    pub editions: Vec<Edition>,
    pub workshop_dir: Option<PathBuf>,
    /// The Wine prefix a Windows copy runs in on Linux.
    #[serde(default)]
    pub prefix: Option<PathBuf>,
    /// Where each edition of Feral's Mac port keeps its `xcomgame` folder, found or chosen.
    #[serde(default)]
    pub data_dirs: BTreeMap<Edition, PathBuf>,
    /// Editions of Feral's Mac port whose data folder wasn't found, so the person has to choose it.
    #[serde(default)]
    pub missing_data: Vec<Edition>,
}

impl FoundInstall {
    fn new(store: Store, root: PathBuf, workshop_dir: Option<PathBuf>, prefix: Option<PathBuf>) -> Self {
        let editions = editions(&root);
        let (data_dirs, missing_data) = feral_data(&root, &editions);
        Self { store, root, editions, workshop_dir, prefix, data_dirs, missing_data }
    }
}

fn feral_data(root: &Path, editions: &[Edition]) -> (BTreeMap<Edition, PathBuf>, Vec<Edition>) {
    let mut found = BTreeMap::new();
    let mut missing = Vec::new();
    for &edition in editions.iter().filter(|edition| edition.is_feral(root)) {
        match crate::feral::find_data_dir(root, edition) {
            Some(folder) => {
                found.insert(edition, folder);
            }
            None => missing.push(edition),
        }
    }
    (found, missing)
}

/// Probes every store. A store that isn't installed simply contributes nothing.
pub fn detect() -> Vec<FoundInstall> {
    let mut found: Vec<FoundInstall> = Vec::new();
    let heroic = crate::heroic::installs()
        .into_iter()
        .filter(|_| cfg!(target_os = "linux"))
        .filter_map(|install| Some(with_prefix(install_at(install.store, install.root)?, install.prefix)));
    for install in steam::installs().into_iter().chain(epic::installs()).chain(gog::installs()).chain(heroic)
    {
        if !found.iter().any(|known| same_path(&known.root, &install.root)) {
            found.push(install);
        }
    }
    found
}

/// Accepts the install folder or any folder inside it that leads to `XCom2.exe`.
pub fn inspect_folder(picked: &Path) -> Result<FoundInstall> {
    let hit = picked
        .ancestors()
        .find(|folder| !editions(folder).is_empty())
        .ok_or_else(|| Error::NotAGameFolder(picked.to_owned()))?;
    let inside_wotc = hit.file_name().is_some_and(|name| name.eq_ignore_ascii_case(WOTC_FOLDER));
    let root = hit.parent().filter(|_| inside_wotc).unwrap_or(hit);
    let heroic = if cfg!(target_os = "linux") { crate::heroic::installs() } else { Vec::new() };
    if let Some(heroic) = heroic.into_iter().find(|install| same_path(&install.root, root)) {
        let found = install_at(heroic.store, root.to_owned())
            .ok_or_else(|| Error::NotAGameFolder(root.to_owned()))?;
        return Ok(with_prefix(found, heroic.prefix));
    }
    let store = guess_store(root);
    Ok(FoundInstall::new(
        store,
        root.to_owned(),
        steam::workshop_dir_for(root),
        steam::prefix_for(root).filter(|_| store == Store::Steam),
    ))
}

fn install_at(store: Store, root: PathBuf) -> Option<FoundInstall> {
    let workshop_dir = if store == Store::Steam { steam::workshop_dir_for(&root) } else { None };
    let prefix = if store == Store::Steam { steam::prefix_for(&root) } else { None };
    let found = FoundInstall::new(store, root, workshop_dir, prefix);
    (!found.editions.is_empty()).then_some(found)
}

/// Heroic's prefix for a game it installed on Linux.
fn with_prefix(mut found: FoundInstall, prefix: Option<PathBuf>) -> FoundInstall {
    if cfg!(target_os = "linux") {
        found.prefix = prefix;
    }
    found
}

fn editions(root: &Path) -> Vec<Edition> {
    Edition::ALL.into_iter().filter(|edition| edition.exe(root).exists()).collect()
}

fn guess_store(root: &Path) -> Store {
    let has = |predicate: &dyn Fn(&str) -> bool| {
        fs::read_dir(root).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| predicate(&entry.file_name().to_string_lossy().to_ascii_lowercase()))
        })
    };
    if root.components().any(|part| part.as_os_str().eq_ignore_ascii_case("steamapps")) {
        Store::Steam
    } else if has(&|name| name == ".egstore") {
        Store::Epic
    } else if has(&|name| name.starts_with("goggame-")) {
        Store::Gog
    } else {
        Store::Other
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    let normalise =
        |path: &Path| path.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase();
    normalise(left) == normalise(right)
}

mod steam {
    use super::*;

    pub fn installs() -> Vec<FoundInstall> {
        steam_dirs()
            .iter()
            .flat_map(|steam| libraries(steam))
            .filter_map(|library| {
                let manifest = library.join("steamapps").join(format!("appmanifest_{STEAM_APP_ID}.acf"));
                let folder = vdf_value(&fs::read_to_string(manifest).ok()?, "installdir")?;
                install_at(Store::Steam, library.join("steamapps").join("common").join(folder))
            })
            .collect()
    }

    /// `<library>\steamapps\workshop\content\268500` for a game under `<library>\steamapps\common`.
    pub fn workshop_dir_for(root: &Path) -> Option<PathBuf> {
        let steamapps = root
            .ancestors()
            .find(|folder| folder.file_name().is_some_and(|name| name.eq_ignore_ascii_case("steamapps")))?;
        Some(steamapps.join("workshop").join("content").join(STEAM_APP_ID))
    }

    fn libraries(steam: &Path) -> Vec<PathBuf> {
        let listed = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf"))
            .map(|vdf| vdf_values(&vdf, "path").into_iter().map(PathBuf::from).collect::<Vec<_>>())
            .unwrap_or_default();
        let mut libraries = vec![steam.to_owned()];
        for library in listed {
            if !libraries.iter().any(|known| same_path(known, &library)) {
                libraries.push(library);
            }
        }
        libraries
    }

    /// Every value stored under `key` in Valve's text key-value format.
    pub fn vdf_values(vdf: &str, key: &str) -> Vec<String> {
        vdf.lines()
            .filter_map(|line| {
                let mut quoted = line.trim().split('"').skip(1).step_by(2);
                let name = quoted.next()?;
                let value = quoted.next()?;
                name.eq_ignore_ascii_case(key).then(|| value.replace("\\\\", "\\"))
            })
            .collect()
    }

    pub fn vdf_value(vdf: &str, key: &str) -> Option<String> {
        vdf_values(vdf, key).into_iter().next()
    }

    #[cfg(windows)]
    fn steam_dirs() -> Vec<PathBuf> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

        let read = |hive, key: &str, value: &str| {
            RegKey::predef(hive).open_subkey(key).and_then(|key| key.get_value::<String, _>(value)).ok()
        };
        [
            read(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
            read(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
            read(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
        ]
        .into_iter()
        .flatten()
        .map(|path| PathBuf::from(path.replace('/', "\\")))
        .filter(|path| path.is_dir())
        .collect()
    }

    /// Steam's folder, as a Mac, a regular Linux install, a Steam Deck and the Flatpak keep it.
    #[cfg(not(windows))]
    fn steam_dirs() -> Vec<PathBuf> {
        let Some(home) = dirs::home_dir() else { return Vec::new() };
        let in_home = [
            ".local/share/Steam",
            ".steam/steam",
            ".steam/root",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ]
        .map(|candidate| home.join(candidate));
        let mut found: Vec<PathBuf> = Vec::new();
        for candidate in dirs::data_dir().map(|data| data.join("Steam")).into_iter().chain(in_home) {
            let Ok(folder) = candidate.canonicalize() else { continue };
            if folder.join("steamapps").is_dir() && !found.contains(&folder) {
                found.push(folder);
            }
        }
        found
    }

    /// The prefix Proton runs the game in, kept beside the game in the same Steam library.
    pub fn prefix_for(root: &Path) -> Option<PathBuf> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        let steamapps = root
            .ancestors()
            .find(|folder| folder.file_name().is_some_and(|name| name.eq_ignore_ascii_case("steamapps")))?;
        Some(steamapps.join("compatdata").join(STEAM_APP_ID).join("pfx"))
    }
}

mod epic {
    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Manifest {
        app_name: String,
        install_location: PathBuf,
    }

    /// The current launcher keeps a journal of installs; the one before it wrote a manifest per game.
    pub fn installs() -> Vec<FoundInstall> {
        let journalled = crate::epic::journal()
            .and_then(|journal| crate::epic::install_dir(&journal))
            .and_then(|root| install_at(Store::Epic, root));
        let listed = manifests_dir().map(|manifests| installs_in(&manifests)).unwrap_or_default();
        journalled.into_iter().chain(listed).collect()
    }

    pub fn installs_in(manifests: &Path) -> Vec<FoundInstall> {
        let Ok(entries) = fs::read_dir(manifests) else { return Vec::new() };
        entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("item")))
            .filter_map(|path| serde_json::from_slice::<Manifest>(&fs::read(path).ok()?).ok())
            .filter(|manifest| manifest.app_name.eq_ignore_ascii_case(EPIC_APP_NAME))
            .filter_map(|manifest| install_at(Store::Epic, manifest.install_location))
            .collect()
    }

    fn manifests_dir() -> Option<PathBuf> {
        let program_data = std::env::var_os("ProgramData")?;
        Some(
            PathBuf::from(program_data).join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests"),
        )
    }
}

mod gog {
    use super::*;

    /// Galaxy lists its games under `GOG.com\Games`. The offline installer may not, but like
    /// every installer it leaves an uninstall entry that names the folder.
    #[cfg(windows)]
    pub fn installs() -> Vec<FoundInstall> {
        use winreg::RegKey;
        use winreg::enums::HKEY_LOCAL_MACHINE;

        use crate::game::GOG_PRODUCT_ID;

        let read = |key: String, value: &str| {
            RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey(key)
                .and_then(|key| key.get_value::<String, _>(value))
                .ok()
        };
        let galaxy = [r"SOFTWARE\WOW6432Node\GOG.com\Games", r"SOFTWARE\GOG.com\Games"]
            .map(|games| read(format!(r"{games}\{GOG_PRODUCT_ID}"), "path"));
        let uninstall = [
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ]
        .map(|entries| read(format!(r"{entries}\{GOG_PRODUCT_ID}_is1"), "InstallLocation"));
        galaxy
            .into_iter()
            .chain(uninstall)
            .flatten()
            .filter_map(|path| install_at(Store::Gog, PathBuf::from(path)))
            .collect()
    }

    #[cfg(not(windows))]
    pub fn installs() -> Vec<FoundInstall> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_install(root: &Path, editions: &[Edition]) {
        for edition in editions {
            let exe = edition.exe(root);
            fs::create_dir_all(exe.parent().unwrap()).unwrap();
            fs::write(exe, "").unwrap();
        }
    }

    #[test]
    fn reads_library_paths_and_install_folder_from_vdf() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\"\n\t}\n}";
        assert_eq!(steam::vdf_values(vdf, "path"), ["C:\\Program Files (x86)\\Steam", "D:\\Games"]);
        assert_eq!(
            steam::vdf_value("\t\"installdir\"\t\t\"XCOM 2\"", "installdir").as_deref(),
            Some("XCOM 2")
        );
    }

    #[test]
    fn finds_the_install_from_any_folder_inside_it() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("steamapps").join("common").join("XCOM 2");
        fake_install(&root, &[Edition::Base, Edition::Wotc]);

        let found = inspect_folder(&Edition::Wotc.exe(&root)).unwrap();
        assert_eq!(found.root, root);
        assert_eq!(found.editions, [Edition::Base, Edition::Wotc]);
        assert_eq!(found.store, Store::Steam);
        assert_eq!(found.workshop_dir, Some(folder.path().join("steamapps/workshop/content/268500")));
        let proton = folder.path().join("steamapps/compatdata/268500/pfx");
        assert_eq!(found.prefix, if cfg!(target_os = "linux") { Some(proton) } else { None });
    }

    #[test]
    fn a_folder_without_the_game_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        assert!(matches!(inspect_folder(folder.path()), Err(Error::NotAGameFolder(_))));
    }

    #[test]
    fn reads_epic_manifests_and_recognises_the_store_folder() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("XCOM2");
        fake_install(&root, &[Edition::Wotc]);
        fs::create_dir_all(root.join(".egstore")).unwrap();
        let manifests = folder.path().join("Manifests");
        fs::create_dir_all(&manifests).unwrap();
        let manifest =
            serde_json::json!({ "AppName": EPIC_APP_NAME, "InstallLocation": root, "LaunchExecutable": "x" });
        fs::write(manifests.join("A.item"), manifest.to_string()).unwrap();
        fs::write(manifests.join("B.item"), r#"{"AppName":"other","InstallLocation":"C:\\Else"}"#).unwrap();

        let found = epic::installs_in(&manifests);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].editions, [Edition::Wotc]);
        assert_eq!(inspect_folder(&root).unwrap().store, Store::Epic);
    }
}
