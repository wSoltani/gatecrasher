//! Cooked mod packages point at the game's textures by their place in the game's texture cache
//! files. Mods are cooked against the Steam version; the Epic version keeps the same textures at
//! other places, and the game stops when it reads one from the wrong place. The game's own cooker
//! data lists where each texture is, so a mod's packages can be checked and corrected with
//! nothing but the game.

mod mips;
mod table;
#[cfg(test)]
pub(crate) mod testing;

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

pub use self::mips::{Compared, Misplaced, compare};
pub use self::table::{Place, Table};
use crate::archive::Progress;
use crate::error::{Error, Result};
use crate::upk::{self, Package};

const COOKER_DATA: &str = "GlobalPersistentCookerData.upk";
/// A package of the game itself. The cooker data is trusted once it fits this one.
const WITNESS: &str = "Engine";
/// Sits beside a compressed package. A corrected one is not compressed, and the game refuses
/// such a package while this file is there.
const SIZE_SUFFIX: &str = ".uncompressed_size";
/// Changes whenever a look finds out more than before, so earlier results are looked at again.
const LOOK: &str = "3";

/// What a look at a mod's packages found, and the state of the files it was found in.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Checked {
    pub stamp: String,
    /// Mips the mod expects somewhere else than the game keeps them.
    pub misplaced: u32,
    /// Cooked packages that were read in full.
    pub read: u32,
    /// Cooked packages that could not be read in full, by their path in the mod's folder.
    /// Nothing is known about their textures.
    pub unread: Vec<String>,
}

impl Checked {
    pub fn new(stamp: String, looked: Looked) -> Self {
        Self { stamp, misplaced: looked.misplaced, read: looked.read, unread: looked.unread }
    }
}

/// What going through a mod's packages found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Looked {
    /// Mips that are not where the game keeps them; after a correction, the mips corrected.
    pub misplaced: u32,
    pub read: u32,
    pub unread: Vec<String>,
}

impl Looked {
    /// Opens a package file when the cooker may have made it.
    fn open(&mut self, folder: &Path, path: &Path, read: ReadCooked) -> Option<Package> {
        let problem = match read(path) {
            Ok(None) => return None,
            Ok(Some(content)) => match Package::read(content) {
                Ok(package) => return Some(package),
                Err(problem) => problem.to_string(),
            },
            Err(problem) => problem.to_string(),
        };
        self.skip(folder, path, &problem);
        None
    }

    /// Counts a package as read, unless some of its textures could not be.
    fn count(&mut self, folder: &Path, path: &Path, compared: &Compared) {
        match compared.unread {
            0 => self.read += 1,
            textures => {
                self.skip(folder, path, &format!("{textures} textures are laid out in an unknown way"))
            }
        }
    }

    fn skip(&mut self, folder: &Path, path: &Path, problem: &str) {
        log::warn!("could not read all of {}: {problem}", path.display());
        let inside = path.strip_prefix(folder).unwrap_or(path);
        self.unread.push(inside.to_string_lossy().replace('\\', "/"));
    }
}

fn unfit(detail: impl ToString) -> Error {
    Error::EpicPatch { of_game: true, detail: detail.to_string() }
}

fn read_package(path: &Path) -> Result<Package> {
    let file = fs::read(path).map_err(Error::io("read", path))?;
    Package::read(file).map_err(|problem| unfit(format!("{}: {problem}", path.display())))
}

fn own_name(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// Reads where the game keeps its textures from the cooker data in its cooked folder.
pub fn table(cooked: &Path) -> Result<Table> {
    let table = Table::read(&read_package(&cooked.join(COOKER_DATA))?).map_err(unfit)?;
    let witness = compare(&read_package(&cooked.join(format!("{WITNESS}.upk")))?, WITNESS, &table);
    if witness.right == 0 || !witness.misplaced.is_empty() {
        return Err(unfit("the cooker data does not describe the game's own packages"));
    }
    Ok(table)
}

fn package_files(folder: &Path) -> Vec<(PathBuf, fs::Metadata)> {
    let mut files: Vec<_> = WalkDir::new(folder)
        .into_iter()
        .flatten()
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry.path().extension().is_some_and(|extension| {
                extension.eq_ignore_ascii_case("upk") || extension.eq_ignore_ascii_case("umap")
            })
        })
        .filter_map(|entry| Some((entry.path().to_owned(), entry.metadata().ok()?)))
        .collect();
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn modified(meta: &fs::Metadata) -> u128 {
    let since = meta.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_nanos())
}

/// The size and age of the game's cooker data, to tell when the game has changed.
pub fn game_state(cooked: &Path) -> (u64, u128) {
    fs::metadata(cooked.join(COOKER_DATA)).map_or((0, 0), |meta| (meta.len(), modified(&meta)))
}

/// Tells one state of a mod's packages and the game's texture list from another, without
/// opening a file.
pub fn stamp(folder: &Path, cooked: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    add(LOOK.as_bytes());
    let (size, age) = game_state(cooked);
    add(&size.to_le_bytes());
    add(&age.to_le_bytes());
    for (path, meta) in package_files(folder) {
        add(path.strip_prefix(folder).unwrap_or(&path).to_string_lossy().to_lowercase().as_bytes());
        add(&meta.len().to_le_bytes());
        add(&modified(&meta).to_le_bytes());
    }
    format!("{hash:016x}")
}

/// A package file's content when the cooker may have made it. Anything else in a mod is left
/// alone and never read in full.
pub fn read_cooked(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut file = File::open(path)?;
    let mut start = [0; 512];
    let read = file.read(&mut start)?;
    if !upk::may_be_cooked(&start[..read]) {
        return Ok(None);
    }
    let mut content = start[..read].to_vec();
    file.read_to_end(&mut content)?;
    Ok(Some(content))
}

/// Reads a package file's content with `read_cooked`, at a moment the caller picks.
pub type ReadCooked<'a> = &'a dyn Fn(&Path) -> io::Result<Option<Vec<u8>>>;

/// The total `progress` reaches while a folder is checked or corrected.
pub fn work(folder: &Path) -> u64 {
    package_files(folder).iter().map(|(_, meta)| meta.len()).sum()
}

/// Goes through a mod folder's cooked packages and counts the mips that are not where the game
/// keeps them. `progress` counts the bytes of the package files gone through.
pub fn check(folder: &Path, table: &Table, progress: &Progress, read: ReadCooked) -> Result<Looked> {
    let mut looked = Looked::default();
    for (path, meta) in package_files(folder) {
        if let Some(package) = looked.open(folder, &path, read) {
            let compared = compare(&package, &own_name(&path), table);
            looked.misplaced += compared.misplaced.len() as u32;
            looked.count(folder, &path, &compared);
        }
        progress.add(meta.len())?;
    }
    Ok(looked)
}

/// Gives every misplaced mip in a mod folder the place the game keeps it at. A package is
/// replaced only once its corrected form has been read back.
pub fn correct(folder: &Path, table: &Table, progress: &Progress) -> Result<Looked> {
    let mut looked = Looked::default();
    for (path, meta) in package_files(folder) {
        if let Some(package) = looked.open(folder, &path, &read_cooked) {
            let name = own_name(&path);
            let compared = compare(&package, &name, table);
            looked.count(folder, &path, &compared);
            if !compared.misplaced.is_empty() {
                write(&path, &name, package.into_image(), &compared.misplaced, table)?;
                looked.misplaced += compared.misplaced.len() as u32;
            }
        }
        progress.add(meta.len())?;
    }
    Ok(looked)
}

fn write(path: &Path, name: &str, mut image: Vec<u8>, misplaced: &[Misplaced], table: &Table) -> Result<()> {
    let refused = || {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        Error::Invalid(format!("Gatecrasher couldn’t patch {file} and left it as it was."))
    };
    for mip in misplaced {
        upk::put_i32(&mut image, mip.at, mip.size).map_err(|_| refused())?;
        upk::put_i32(&mut image, mip.at + 4, mip.offset).map_err(|_| refused())?;
    }
    let image = match Package::read(image) {
        Ok(package) if compare(&package, name, table).misplaced.is_empty() => package.into_image(),
        _ => return Err(refused()),
    };
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    let written = fs::write(&partial, image)
        .map_err(Error::io("write", &partial))
        .and_then(|()| fs::rename(&partial, path).map_err(Error::io("write", path)));
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written?;
    let mut size_file = path.as_os_str().to_owned();
    size_file.push(SIZE_SUFFIX);
    let size_file = PathBuf::from(size_file);
    if size_file.exists() {
        fs::remove_file(&size_file).map_err(Error::io("remove", &size_file))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::testing::{
        corrected_package, cut_texture_package, defining_package, mod_package, uncooked_package, write_game,
    };
    use super::*;

    #[test]
    fn the_games_list_says_where_each_mip_is() {
        let game = tempfile::tempdir().unwrap();
        write_game(game.path());
        let table = table(game.path()).unwrap();
        assert_eq!(table.len(), 3);
        let place = table.place("pack.BASE", 1).unwrap();
        assert_eq!((place.elements, place.size, place.offset), (1024, 300, 4700));
        assert_eq!(place.cache, "textures_xpack_");
        assert!(table.place("Pack.Base", 2).is_none() && table.place("Pack.Own", 0).is_none());
    }

    #[test]
    fn a_list_that_does_not_fit_the_games_own_packages_is_refused() {
        let game = tempfile::tempdir().unwrap();
        write_game(game.path());
        fs::write(game.path().join("Engine.upk"), mod_package(false)).unwrap();
        assert!(matches!(table(game.path()), Err(Error::EpicPatch { of_game: true, .. })));

        fs::write(game.path().join("Engine.upk"), uncooked_package()).unwrap();
        fs::write(game.path().join(COOKER_DATA), uncooked_package()).unwrap();
        assert!(table(game.path()).is_err());
        fs::remove_file(game.path().join(COOKER_DATA)).unwrap();
        assert!(matches!(table(game.path()), Err(Error::Io { .. })));
    }

    #[test]
    fn only_the_games_textures_at_another_place_count_and_are_corrected() {
        let game = tempfile::tempdir().unwrap();
        write_game(game.path());
        let table = table(game.path()).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let cooked = folder.path().join("CookedPCConsole");
        fs::create_dir_all(folder.path().join("Content")).unwrap();
        fs::create_dir_all(&cooked).unwrap();
        fs::write(cooked.join("Plain.upk"), mod_package(false)).unwrap();
        fs::write(cooked.join("Map.UMAP"), mod_package(true)).unwrap();
        fs::write(cooked.join("Map.UMAP.uncompressed_size"), "1").unwrap();
        fs::write(folder.path().join("Content/Uncooked.upk"), uncooked_package()).unwrap();
        let mut older = uncooked_package();
        older[4..8].copy_from_slice(&(845_u32 | 98 << 16).to_le_bytes());
        fs::write(folder.path().join("Content/Older.upk"), older).unwrap();
        fs::write(folder.path().join("Content/Broken.upk"), &mod_package(false)[..300]).unwrap();
        fs::write(folder.path().join("Readme.txt"), "upk").unwrap();

        let total = work(folder.path());
        let seen = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let told = std::sync::Arc::clone(&seen);
        let progress = Progress::new(total, std::sync::Arc::default(), move |done| {
            told.store(done, std::sync::atomic::Ordering::Relaxed);
        });
        let before = stamp(folder.path(), game.path());
        let found = |misplaced| Looked { misplaced, read: 2, unread: vec!["Content/Broken.upk".into()] };
        assert_eq!(check(folder.path(), &table, &progress, &read_cooked).unwrap(), found(2));
        assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), total);
        assert_eq!(stamp(folder.path(), game.path()), before);

        assert_eq!(correct(folder.path(), &table, &Progress::silent()).unwrap(), found(2));
        assert_eq!(fs::read(cooked.join("Plain.upk")).unwrap(), corrected_package());
        assert_eq!(fs::read(cooked.join("Map.UMAP")).unwrap(), corrected_package());
        assert!(!cooked.join("Map.UMAP.uncompressed_size").exists());
        assert_eq!(fs::read(folder.path().join("Content/Uncooked.upk")).unwrap(), uncooked_package());
        assert_eq!(fs::read_dir(&cooked).unwrap().count(), 2);
        assert_ne!(stamp(folder.path(), game.path()), before);
        assert_eq!(check(folder.path(), &table, &Progress::silent(), &read_cooked).unwrap(), found(0));
        assert_eq!(correct(folder.path(), &table, &Progress::silent()).unwrap(), found(0));
    }

    #[test]
    fn a_package_with_a_texture_that_cannot_be_read_is_named_and_still_corrected() {
        let game = tempfile::tempdir().unwrap();
        write_game(game.path());
        let table = table(game.path()).unwrap();
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("Content/Maps")).unwrap();
        fs::write(folder.path().join("Content/Maps/Cut.upk"), cut_texture_package()).unwrap();
        fs::write(folder.path().join("Defining.upk"), defining_package()).unwrap();

        let found = |misplaced| Looked { misplaced, read: 1, unread: vec!["Content/Maps/Cut.upk".into()] };
        assert_eq!(check(folder.path(), &table, &Progress::silent(), &read_cooked).unwrap(), found(1));
        assert_eq!(correct(folder.path(), &table, &Progress::silent()).unwrap(), found(1));
        assert_eq!(check(folder.path(), &table, &Progress::silent(), &read_cooked).unwrap(), found(0));
        assert_eq!(fs::read(folder.path().join("Defining.upk")).unwrap(), defining_package());
    }

    #[test]
    fn a_stopped_look_says_so() {
        let game = tempfile::tempdir().unwrap();
        write_game(game.path());
        let table = table(game.path()).unwrap();
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("Plain.upk"), mod_package(false)).unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let progress = Progress::new(1, stop, |_| {});
        assert!(matches!(check(folder.path(), &table, &progress, &read_cooked), Err(Error::Cancelled)));
    }

    /// Game and mod files can't live in the repository. Point `GATECRASHER_TEXTURE_FIXTURES` at
    /// a folder with `game` (the Epic build's `GlobalPersistentCookerData.upk` and `Engine.upk`)
    /// and `mod` (cooked packages of a mod built for Steam) to run this.
    #[test]
    fn a_real_mod_is_found_misplaced_and_corrected() {
        let Some(fixtures) = std::env::var_os("GATECRASHER_TEXTURE_FIXTURES").map(PathBuf::from) else {
            eprintln!("skipped: GATECRASHER_TEXTURE_FIXTURES is not set");
            return;
        };
        let started = std::time::Instant::now();
        let table = table(&fixtures.join("game")).unwrap();
        eprintln!("{} places read in {:?}", table.len(), started.elapsed());

        let folder = tempfile::tempdir().unwrap();
        for entry in fs::read_dir(fixtures.join("mod")).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), folder.path().join(entry.file_name())).unwrap();
        }
        let before = stamp(folder.path(), &fixtures.join("game"));
        let started = std::time::Instant::now();
        let looked = check(folder.path(), &table, &Progress::silent(), &read_cooked).unwrap();
        eprintln!("{looked:?}, checked in {:?}", started.elapsed());
        assert!(looked.misplaced > 0 && looked.unread.is_empty());

        let started = std::time::Instant::now();
        assert_eq!(correct(folder.path(), &table, &Progress::silent()).unwrap(), looked);
        eprintln!("corrected in {:?}", started.elapsed());
        let after = check(folder.path(), &table, &Progress::silent(), &read_cooked).unwrap();
        assert_eq!(after, Looked { misplaced: 0, ..looked });
        assert_ne!(stamp(folder.path(), &fixtures.join("game")), before);
        assert!(
            fs::read_dir(folder.path())
                .unwrap()
                .flatten()
                .all(|entry| { entry.path().extension().is_some_and(|extension| extension != "part") })
        );
    }
}
