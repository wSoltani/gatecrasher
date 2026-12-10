//! The Community Highlander on the Epic build of War of the Chosen. That build signs players in
//! through Epic and stops while loading the Highlander's `Engine` and `XComGame` packages, which
//! are built from the Steam version's script. The patch gives the objects that differ the content
//! they have in the game's own packages, so it needs nothing but the game and the Highlander.

mod recipe;

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use self::recipe::Recipe;
use crate::error::{Error, Result};
use crate::upk::{Package, Unreadable, World};

pub const COOKED: &str = "CookedPCConsole";
/// The packages the game's script lives in, in the order they build on each other.
const SCRIPT: [&str; 3] = ["Core", "Engine", "XComGame"];
/// Sits beside a compressed package. The patched ones are not compressed, and the game refuses
/// such a package while this file is there.
const SIZE_SUFFIX: &str = ".uncompressed_size";
/// How a package that is not compressed starts: the tag, then the package version.
const PLAIN: [u8; 8] = [0xC1, 0x83, 0x2A, 0x9E, 0x4D, 0x03, 0x78, 0x00];

fn file(folder: &Path, package: &str) -> PathBuf {
    folder.join(format!("{package}.upk"))
}

fn size_file(folder: &Path, package: &str) -> PathBuf {
    folder.join(format!("{package}.upk{SIZE_SUFFIX}"))
}

fn patched(recipe: &Recipe) -> [(&'static str, &recipe::Part); 2] {
    [(SCRIPT[1], &recipe.engine), (SCRIPT[2], &recipe.game)]
}

/// Whether a Highlander folder holds packages the Epic build loads. Looks at the start of two
/// files and no further, so the checks can ask every time.
pub fn is_patched(highlander: &Path) -> bool {
    let cooked = highlander.join(COOKED);
    SCRIPT[1..].iter().all(|package| {
        let mut start = [0; 8];
        let plain = File::open(file(&cooked, package)).and_then(|mut file| file.read_exact(&mut start));
        plain.is_ok() && start == PLAIN && !size_file(&cooked, package).exists()
    })
}

/// Patches the Highlander in `highlander` with the game's own packages from `game_cooked`.
/// The Highlander's files change only once both patched packages are written out.
pub fn patch(game_cooked: &Path, highlander: &Path) -> Result<()> {
    let read = |folder: &Path, package: &str, of_game: bool| -> Result<Package> {
        let path = file(folder, package);
        let unreadable =
            |problem: Unreadable| Error::EpicPatch { of_game, detail: format!("{package}: {problem}") };
        Package::read(fs::read(&path).map_err(Error::io("read", &path))?).map_err(unreadable)
    };
    let mut stock = Vec::new();
    for package in SCRIPT {
        stock.push((package, read(game_cooked, package, true)?));
    }
    let world = World::new(stock);
    let recipe = Recipe::built_in();
    let cooked = highlander.join(COOKED);

    let partial = |package: &str| cooked.join(format!("{package}.upk.part"));
    let written = patched(&recipe).into_iter().try_for_each(|(package, part)| {
        let mut target = read(&cooked, package, false)?;
        let stock = SCRIPT.iter().position(|name| *name == package).unwrap_or_default();
        part.apply(&mut target, &world, stock).map_err(|problem| Error::EpicPatch {
            of_game: false,
            detail: format!("{package}: {problem}"),
        })?;
        fs::write(partial(package), target.write()).map_err(Error::io("write", partial(package)))
    });
    if let Err(error) = written {
        for (package, _) in patched(&recipe) {
            let _ = fs::remove_file(partial(package));
        }
        return Err(error);
    }
    for (package, _) in patched(&recipe) {
        let target = file(&cooked, package);
        fs::rename(partial(package), &target).map_err(Error::io("write", &target))?;
        let size = size_file(&cooked, package);
        if size.exists() {
            fs::remove_file(&size).map_err(Error::io("remove", size))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Game files can't live in the repository. Point `GATECRASHER_EPIC_FIXTURES` at a folder
    /// with `game` (the Epic build's Core, Engine and XComGame packages), `highlander` (an
    /// official Highlander's `CookedPCConsole`) and `expected` (the patched Engine and XComGame)
    /// to run this.
    #[test]
    fn the_patch_rebuilds_packages_known_to_work_in_the_game() {
        let Some(fixtures) = std::env::var_os("GATECRASHER_EPIC_FIXTURES").map(PathBuf::from) else {
            eprintln!("skipped: GATECRASHER_EPIC_FIXTURES is not set");
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        let cooked = folder.path().join(COOKED);
        fs::create_dir_all(&cooked).unwrap();
        for entry in fs::read_dir(fixtures.join("highlander")).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), cooked.join(entry.file_name())).unwrap();
        }
        assert!(!is_patched(folder.path()));

        patch(&fixtures.join("game"), folder.path()).unwrap();

        assert!(is_patched(folder.path()));
        for package in &SCRIPT[1..] {
            let (made, expected) = (file(&cooked, package), file(&fixtures.join("expected"), package));
            assert!(fs::read(made).unwrap() == fs::read(expected).unwrap(), "{package} differs");
            assert!(!cooked.join(format!("{package}.upk.part")).exists());
        }
        assert!(size_file(&cooked, "Core").exists());
        assert!(matches!(
            patch(&fixtures.join("game"), folder.path()),
            Err(Error::EpicPatch { of_game: false, .. })
        ));
    }

    #[test]
    fn a_folder_with_compressed_or_missing_packages_is_not_patched() {
        let folder = tempfile::tempdir().unwrap();
        let cooked = folder.path().join(COOKED);
        fs::create_dir_all(&cooked).unwrap();
        assert!(!is_patched(folder.path()));
        fs::write(file(&cooked, "Engine"), PLAIN).unwrap();
        fs::write(file(&cooked, "XComGame"), [0xC1, 0x83, 0x2A, 0x9E, 0, 0, 2, 0]).unwrap();
        assert!(!is_patched(folder.path()));
        fs::write(file(&cooked, "XComGame"), PLAIN).unwrap();
        assert!(is_patched(folder.path()));
        fs::write(size_file(&cooked, "Engine"), "5097292").unwrap();
        assert!(!is_patched(folder.path()));
    }

    #[test]
    fn the_built_in_recipe_loads() {
        Recipe::built_in();
    }
}
