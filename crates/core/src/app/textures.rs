//! Looks at where the cooked packages of a game's mods expect the game's textures, and corrects
//! them on request. Only a copy of the game that arranges its texture files anew is looked at.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use super::{App, Event, Outcome};
use crate::archive::Progress;
use crate::error::{Error, Result};
use crate::game::Game;
use crate::library;
use crate::storage::Change;
use crate::texture_cache::{self, Checked, Looked, Table};

/// The game's texture list as it was read, with the state of the file it came from.
type ReadTable = (PathBuf, (u64, u128), Arc<Table>);

/// Keeps the looking to one game at a time and to once per game until its mods change.
#[derive(Default)]
pub(super) struct Looks {
    looking: AtomicBool,
    seen: Mutex<HashSet<i64>>,
    table: Mutex<Option<ReadTable>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Looks {
    fn start(&self, game_id: i64) -> bool {
        let mut seen = locked(&self.seen);
        if seen.contains(&game_id) || self.looking.swap(true, Ordering::SeqCst) {
            return false;
        }
        seen.insert(game_id)
    }

    fn finish(&self) {
        self.looking.store(false, Ordering::SeqCst);
    }

    /// Has the game's mods looked at again the next time its library is read.
    pub(super) fn forget(&self, game_id: i64) {
        locked(&self.seen).remove(&game_id);
    }
}

impl App {
    /// Where the game keeps its textures, read once for as long as the game stays as it is.
    fn texture_table(&self, game: &Game) -> Result<Arc<Table>> {
        let cooked = game.cooked_dir();
        let state = texture_cache::game_state(&cooked);
        let mut known = locked(&self.textures.table);
        match &*known {
            Some((folder, read_at, table)) if *folder == cooked && *read_at == state => Ok(Arc::clone(table)),
            _ => {
                let table = Arc::new(texture_cache::table(&cooked)?);
                *known = Some((cooked, state, Arc::clone(&table)));
                Ok(table)
            }
        }
    }

    /// Looks in the background at the mods whose packages changed since they were last looked
    /// at. `Event::Library` says when there is more to show.
    pub(super) fn look_at_textures(&self, game: &Game, mods: &[library::Mod]) {
        if !game.arranges_textures_anew() {
            return;
        }
        let folders: Vec<(String, PathBuf)> = mods
            .iter()
            .filter(|found| found.error.is_none() && found.removable())
            .map(|found| (found.dlc_name.clone(), found.folder.clone()))
            .collect();
        let Some(app) = self.me.upgrade() else { return };
        if folders.is_empty() || !self.textures.start(game.id) {
            return;
        }
        let game = game.clone();
        thread::spawn(move || {
            match app.store_textures(&game, &folders) {
                Ok(true) => (app.emit)(Event::Library { game_id: game.id }),
                Ok(false) => {}
                Err(error) => log::warn!("could not look at the textures of mods: {error}"),
            }
            app.textures.finish();
        });
    }

    /// Reads one package file while nothing else changes game files, so a file is never open
    /// when an install, a removal or a patch wants to move it.
    fn read_between_writes(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        let _reading = locked(&self.writes);
        texture_cache::read_cooked(path)
    }

    fn store_textures(&self, game: &Game, folders: &[(String, PathBuf)]) -> Result<bool> {
        let cooked = game.cooked_dir();
        let meta = self.storage.mod_meta(game.id)?;
        let mut table = None;
        let mut changed = false;
        for (dlc_name, folder) in folders {
            let known = meta.get(&dlc_name.to_lowercase()).and_then(|meta| meta.textures.as_ref());
            let stamp = texture_cache::stamp(folder, &cooked);
            if known.is_some_and(|known| known.stamp == stamp) {
                continue;
            }
            let table = match &table {
                Some(table) => table,
                None => table.insert(self.texture_table(game)?),
            };
            let read = |path: &Path| self.read_between_writes(path);
            let looked = texture_cache::check(folder, table, &Progress::silent(), &read)?;
            let checked = Checked::new(stamp, looked);
            changed |= known.is_none_or(|known| {
                (known.misplaced, known.read, &known.unread)
                    != (checked.misplaced, checked.read, &checked.unread)
            });
            self.storage.update_mod_meta(game.id, dlc_name, |meta| meta.textures = Some(checked))?;
        }
        Ok(changed)
    }

    /// Looks at a mod that is unpacked and about to move into `game`. `None` when the game needs
    /// no look or can't be read; the mod is then looked at once it is installed.
    pub(super) fn check_arriving(
        &self,
        game: &Game,
        folder: &Path,
        progress: &Progress,
    ) -> Result<Option<Checked>> {
        if !game.arranges_textures_anew() {
            return Ok(None);
        }
        let table = match self.texture_table(game) {
            Ok(table) => table,
            Err(error) => {
                log::warn!("could not read where the game keeps its textures: {error}");
                return Ok(None);
            }
        };
        let looked = texture_cache::check(folder, &table, progress, &texture_cache::read_cooked)?;
        Ok(Some(Checked::new(texture_cache::stamp(folder, &game.cooked_dir()), looked)))
    }

    /// Gives a mod's cooked packages the places this game keeps its textures at.
    /// `Event::Patch` says how far it has got.
    pub(super) fn patch_textures(&self, game_id: i64, key: &str) -> Result<Outcome> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let (folder, info, _) = Self::infos(&game, &[key.to_owned()])?
            .pop()
            .ok_or_else(|| Error::NotFound("The mod to patch".into()))?;
        let table = self.texture_table(&game)?;

        let total = texture_cache::work(&folder);
        let (app, told) = (self.me.clone(), key.to_owned());
        let progress = Progress::new(total, Arc::default(), move |done| {
            if let Some(app) = app.upgrade() {
                (app.emit)(Event::Patch { key: told.clone(), done, total });
            }
        });
        // Whatever happens, the folder is looked at afresh: a patch that stops half way leaves
        // some packages corrected.
        self.textures.forget(game.id);
        let corrected = texture_cache::correct(&folder, &table, &progress)?;
        let patched = corrected.misplaced > 0;
        let stamp = texture_cache::stamp(&folder, &game.cooked_dir());
        let checked = Checked::new(stamp, Looked { misplaced: 0, ..corrected });
        self.storage.update_mod_meta(game.id, &info.dlc_name, |meta| meta.textures = Some(checked))?;
        if let Ok(mut sizes) = self.sizes.lock() {
            sizes.remove(&folder);
        }
        if patched {
            self.log(&game, Change::TexturesPatched { mods: vec![info.title] }, None, None)?;
        }
        // The patch has no undo; installing the mod again brings back its own files.
        Ok(Outcome { library: self.snapshot(&game)?, activity_id: None })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::app::Library;
    use crate::app::testing::Bench;
    use crate::checks::{Check, Fix};
    use crate::game::Edition;
    use crate::texture_cache::testing::{corrected_package, mod_package, write_game};

    fn cooked_mod(bench: &Bench, name: &str) -> PathBuf {
        let folder = bench.fake.add_mod(name, "RequiresXPACK=true");
        fs::create_dir_all(folder.join("CookedPCConsole")).unwrap();
        fs::write(folder.join("CookedPCConsole/Map.umap"), mod_package(true)).unwrap();
        folder
    }

    /// The library once every mod's packages have been looked at in the background.
    fn looked_at(bench: &Bench) -> Library {
        let mods = bench.library().mods.len();
        let waited = Instant::now();
        loop {
            let meta = bench.app.storage.mod_meta(bench.game.id).unwrap();
            let looked = meta.values().filter(|meta| meta.textures.is_some()).count();
            if looked == mods || waited.elapsed() > Duration::from_secs(10) {
                break bench.app.library(bench.game.id, false).unwrap();
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn misplaced(library: &Library) -> Vec<&crate::checks::Finding> {
        library.findings.iter().filter(|finding| finding.check == Check::SteamTextures).collect()
    }

    #[test]
    fn an_epic_game_finds_a_mod_cooked_for_steam_and_patches_it() {
        let bench = Bench::epic(Edition::Wotc);
        write_game(&bench.game.cooked_dir());
        let folder = cooked_mod(&bench, "Maps");
        bench.fake.add_mod("Plain", "RequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("Maps"), bench.key("Plain")], true).unwrap();

        let library = looked_at(&bench);
        let found = misplaced(&library);
        assert_eq!(found.len(), 1);
        assert!(found[0].blocking && found[0].mods[0].dlc_name == "Maps");
        assert_eq!(found[0].fixes, [Fix::PatchTextures { key: bench.key("Maps"), title: "Maps".into() }]);
        let maps = library.mods.iter().find(|found| found.is("Maps")).unwrap();
        assert_eq!((maps.misplaced_textures, maps.size), (1, library::folder_size(&folder)));

        let patched = bench.app.apply_fix(bench.game.id, found[0].fixes[0].clone()).unwrap();
        assert!(misplaced(&patched.library).is_empty() && patched.activity_id.is_none());
        assert_eq!(fs::read(folder.join("CookedPCConsole/Map.umap")).unwrap(), corrected_package());
        let maps = patched.library.mods.iter().find(|found| found.is("Maps")).unwrap();
        assert_eq!(maps.size, library::folder_size(&folder));
        let log = bench.app.storage.activity(None, 10).unwrap();
        assert_eq!(log[0].change, Change::TexturesPatched { mods: vec!["Maps".into()] });

        bench.app.apply_fix(bench.game.id, found[0].fixes[0].clone()).unwrap();
        assert_eq!(bench.app.storage.activity(None, 10).unwrap().len(), log.len());
        assert!(misplaced(&looked_at(&bench)).is_empty());
    }

    #[test]
    fn a_package_that_cannot_be_read_is_named_and_stays_named_after_a_patch() {
        let bench = Bench::epic(Edition::Wotc);
        write_game(&bench.game.cooked_dir());
        let folder = cooked_mod(&bench, "Maps");
        fs::write(folder.join("CookedPCConsole/Cut.upk"), &mod_package(false)[..300]).unwrap();
        bench.app.set_enabled(bench.game.id, &[bench.key("Maps")], true).unwrap();
        let unread = |library: &Library| {
            let named: Vec<_> = library
                .findings
                .iter()
                .filter(|finding| finding.check == Check::UnreadPackages)
                .cloned()
                .collect();
            (library.mods[0].read_packages, library.mods[0].unread_packages.clone(), named)
        };

        let library = looked_at(&bench);
        let (read, names, named) = unread(&library);
        assert_eq!((read, names), (1, vec!["CookedPCConsole/Cut.upk".to_owned()]));
        assert!(named.len() == 1 && !named[0].blocking && named[0].fixes.is_empty());
        assert_eq!(named[0].mods[0].dlc_name, "Maps");

        let patched = bench.app.apply_fix(bench.game.id, misplaced(&library)[0].fixes[0].clone()).unwrap();
        assert!(misplaced(&patched.library).is_empty());
        assert_eq!(unread(&patched.library), unread(&library));

        fs::remove_file(folder.join("CookedPCConsole/Cut.upk")).unwrap();
        bench.app.library(bench.game.id, true).unwrap();
        let waited = Instant::now();
        while !unread(&bench.library()).1.is_empty() && waited.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(unread(&bench.library()), (1, Vec::new(), Vec::new()));
    }

    #[test]
    fn a_mod_that_is_off_has_no_finding_and_a_changed_one_is_looked_at_again() {
        let bench = Bench::epic(Edition::Wotc);
        write_game(&bench.game.cooked_dir());
        let folder = cooked_mod(&bench, "Maps");
        assert!(misplaced(&looked_at(&bench)).is_empty(), "the mod is off");
        assert_eq!(bench.app.library(bench.game.id, false).unwrap().mods[0].misplaced_textures, 1);

        let on = bench.app.set_enabled(bench.game.id, &[bench.key("Maps")], true).unwrap();
        assert_eq!(misplaced(&on.library).len(), 1);

        fs::write(folder.join("CookedPCConsole/Map.umap"), corrected_package()).unwrap();
        assert!(misplaced(&bench.app.library(bench.game.id, false).unwrap()).len() == 1, "not read again");
        let waited = Instant::now();
        while !misplaced(&bench.library()).is_empty() && waited.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(misplaced(&bench.library()).is_empty());
    }

    #[test]
    fn other_stores_and_games_without_a_readable_list_are_left_alone() {
        let steam = Bench::new(Edition::Wotc);
        write_game(&steam.game.cooked_dir());
        cooked_mod(&steam, "Maps");
        steam.app.set_enabled(steam.game.id, &[steam.key("Maps")], true).unwrap();
        assert!(misplaced(&steam.library()).is_empty());
        assert!(
            steam.app.storage.mod_meta(steam.game.id).unwrap().values().all(|meta| meta.textures.is_none())
        );
        assert!(!steam.app.textures.looking.load(Ordering::SeqCst));

        let epic = Bench::epic(Edition::Wotc);
        cooked_mod(&epic, "Maps");
        epic.app.set_enabled(epic.game.id, &[epic.key("Maps")], true).unwrap();
        let waited = Instant::now();
        while epic.app.textures.looking.load(Ordering::SeqCst) && waited.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(misplaced(&epic.app.library(epic.game.id, false).unwrap()).is_empty());
        let patch = Fix::PatchTextures { key: epic.key("Maps"), title: "Maps".into() };
        assert!(matches!(epic.app.apply_fix(epic.game.id, patch), Err(Error::Io { .. })));
    }
}
