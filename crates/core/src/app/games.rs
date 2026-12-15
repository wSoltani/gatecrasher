use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::App;
use crate::detect::{self, FoundInstall};
use crate::error::{Error, ErrorReport, Result};
use crate::game::{
    self, Edition, Game, LaunchMethod, LaunchOptions, ModRoot, RootKind, Store, WriteMethod, default_mods_dir,
};
use crate::{epic, library, modlist};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RootStatus {
    pub path: PathBuf,
    pub kind: RootKind,
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folders {
    pub game_dir: PathBuf,
    pub exe_found: bool,
    pub config_dir: PathBuf,
    pub config_dir_exists: bool,
    pub mod_roots: Vec<RootStatus>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteTest {
    pub file: PathBuf,
    pub error: Option<ErrorReport>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteTests {
    pub user: WriteTest,
    pub default: WriteTest,
}

/// Where beta 1 pointed an Epic game: the folder the Steam build uses, which the Epic build never reads.
fn corrected_config_dir(game: &Game, my_games: &Path) -> Option<PathBuf> {
    let own = game.edition.user_config_dir(game.store, my_games);
    let shared = game.edition.user_config_dir(Store::Other, my_games);
    (own != shared && game.config_dir == shared && own.is_dir()).then_some(own)
}

/// Where a Windows copy under Wine really keeps its settings, once the game has made them. Before
/// its first start the prefix has no user folder yet, so Proton's `steamuser` was assumed; plain
/// Wine names that folder after the Linux user instead.
fn corrected_wine_config_dir(game: &Game) -> Option<PathBuf> {
    let prefix = game.prefix.as_deref()?;
    let real = game.edition.user_config_dir(game.store, &crate::wine::my_games(prefix));
    (!game.config_dir.is_dir() && real != game.config_dir && real.is_dir()).then_some(real)
}

/// What the user already has Epic pass to the game, so taking over its launch options loses nothing.
fn epic_arguments(store: Store) -> Option<String> {
    let settings = epic::settings_file().filter(|_| store == Store::Epic)?;
    epic::launch_arguments(&settings)
}

impl App {
    pub fn games(&self) -> Result<Vec<Game>> {
        self.storage.games()
    }

    pub(super) fn correct_config_dirs(&self, my_games: &Path) -> Result<()> {
        for mut game in self.storage.games()? {
            let my_games = game.prefix.as_deref().map_or_else(|| my_games.to_owned(), crate::wine::my_games);
            if let Some(folder) =
                corrected_config_dir(&game, &my_games).or_else(|| corrected_wine_config_dir(&game))
            {
                game.config_dir = folder;
                self.storage.save_game(&game)?;
            }
        }
        Ok(())
    }

    /// A stored game, with its settings folder moved to the real one if the game made it in
    /// another user folder of its Wine prefix than the one assumed.
    pub(super) fn settled_game(&self, game_id: i64) -> Result<Game> {
        let mut game = self.storage.game(game_id)?;
        if let Some(folder) = corrected_wine_config_dir(&game) {
            game.config_dir = folder;
            self.storage.save_game(&game)?;
        }
        Ok(game)
    }

    /// How many mods each game has, for the game switcher.
    pub fn mod_counts(&self) -> Result<HashMap<i64, usize>> {
        Ok(self
            .storage
            .games()?
            .iter()
            .map(|game| (game.id, library::mod_folders(&game.mod_roots).len()))
            .collect())
    }

    pub fn detect(&self) -> Vec<FoundInstall> {
        detect::detect()
    }

    pub fn inspect_folder(&self, folder: &Path) -> Result<FoundInstall> {
        detect::inspect_folder(folder)
    }

    /// Stores one game per edition found in the install.
    pub fn add_install(&self, install: &FoundInstall) -> Result<Vec<Game>> {
        let found = detect::inspect_folder(&install.root)?;
        found
            .editions
            .iter()
            .map(|edition| {
                let mut roots =
                    vec![ModRoot { path: default_mods_dir(&found.root, *edition), kind: RootKind::Default }];
                roots.extend(
                    found
                        .workshop_dir
                        .iter()
                        .filter(|folder| folder.is_dir())
                        .map(|folder| ModRoot { path: folder.clone(), kind: RootKind::Workshop }),
                );
                let my_games = install.prefix.as_deref().map_or_else(game::my_games, crate::wine::my_games);
                let config_dir = edition.user_config_dir(install.store, &my_games);
                let mut game =
                    self.storage.add_game(install.store, *edition, &found.root, &config_dir, &roots)?;
                if let Some(arguments) = epic_arguments(install.store) {
                    game.launch_options.extra = arguments;
                    self.storage.save_game(&game)?;
                }
                Ok(game)
            })
            .collect()
    }

    pub fn remove_game(&self, game_id: i64) -> Result<()> {
        self.storage.remove_game(game_id)
    }

    pub fn folders(&self, game_id: i64) -> Result<Folders> {
        let game = self.settled_game(game_id)?;
        Ok(Folders {
            game_dir: game.game_dir(),
            exe_found: game.exe().is_file(),
            config_dir_exists: game.config_dir.is_dir(),
            mod_roots: game
                .mod_roots
                .iter()
                .map(|root| RootStatus {
                    path: root.path.clone(),
                    kind: root.kind,
                    exists: root.path.is_dir(),
                })
                .collect(),
            config_dir: game.config_dir,
        })
    }

    fn change_game(&self, game_id: i64, change: impl FnOnce(&mut Game) -> Result<()>) -> Result<Game> {
        let _writing = self.writes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut game = self.storage.game(game_id)?;
        change(&mut game)?;
        self.storage.save_game(&game)?;
        Ok(game)
    }

    pub fn set_config_dir(&self, game_id: i64, folder: &Path) -> Result<Game> {
        self.change_game(game_id, |game| {
            game.config_dir = folder.to_owned();
            Ok(())
        })
    }

    pub fn add_mod_root(&self, game_id: i64, folder: &Path) -> Result<Game> {
        self.change_game(game_id, |game| {
            if !game.mod_roots.iter().any(|root| root.path == folder) {
                game.mod_roots.push(ModRoot { path: folder.to_owned(), kind: RootKind::Custom });
            }
            Ok(())
        })
    }

    pub fn remove_mod_root(&self, game_id: i64, folder: &Path) -> Result<Game> {
        self.change_game(game_id, |game| {
            game.mod_roots.retain(|root| root.path != folder || root.kind == RootKind::Default);
            Ok(())
        })
    }

    /// Creates a mod folder the game doesn't make by itself.
    pub fn create_mod_root(&self, game_id: i64, folder: &Path) -> Result<()> {
        let game = self.storage.game(game_id)?;
        if !game.mod_roots.iter().any(|root| root.path == folder) {
            return Err(Error::Invalid(format!(
                "{} is not one of this game's mod folders",
                folder.display()
            )));
        }
        fs::create_dir_all(folder).map_err(Error::io("create", folder))
    }

    pub fn set_write_method(&self, game_id: i64, method: WriteMethod) -> Result<Game> {
        self.change_game(game_id, |game| {
            game.write_method = method;
            Ok(())
        })
    }

    pub fn set_launch(&self, game_id: i64, method: LaunchMethod, options: LaunchOptions) -> Result<Game> {
        self.change_game(game_id, |game| {
            game.launch_method = method;
            game.launch_options = options;
            Ok(())
        })
    }

    /// Tries both ways of writing the enabled list, leaving the files as they were.
    pub fn test_writing(&self, game_id: i64) -> Result<WriteTests> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let test = |method, file: PathBuf| WriteTest {
            error: modlist::test_write(&game, method).err().map(|error| ErrorReport::from(&error)),
            file,
        };
        Ok(WriteTests {
            user: test(WriteMethod::User, game.user_mod_options()),
            default: test(WriteMethod::Default, game.default_mod_options()),
        })
    }

    /// Ends first-run setup: each game's current mods become its profile "Default".
    pub fn finish_setup(&self) -> Result<()> {
        for game in self.storage.games()? {
            if self.storage.profiles(game.id)?.is_empty() {
                let enabled = modlist::read_enabled_anywhere(&game)?;
                let profile = self.storage.add_profile(game.id, "Default", &enabled)?;
                self.storage.activate_profile(game.id, profile.id)?;
            }
        }
        let mut settings = self.storage.settings()?;
        settings.setup_done = true;
        settings.usage_data_shown = true;
        if settings.active_game.is_none() {
            let games = self.storage.games()?;
            let preferred = games.iter().find(|game| game.edition == Edition::Wotc).or(games.first());
            settings.active_game = preferred.map(|game| game.id);
        }
        self.storage.save_settings(&settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Bench;

    #[test]
    fn an_epic_game_moves_to_the_folder_the_epic_build_reads() {
        let bench = Bench::new(Edition::Wotc);
        let my_games = bench.fake.folder.path().join("My Games");
        let shared = Edition::Wotc.user_config_dir(Store::Steam, &my_games);
        let own = Edition::Wotc.user_config_dir(Store::Epic, &my_games);
        assert!(own.ends_with("XCOM2 Epic/XCOM2 War of the Chosen/XComGame/Config"));

        let mut game = bench.game.clone();
        game.store = Store::Epic;
        game.config_dir = shared.clone();
        assert_eq!(corrected_config_dir(&game, &my_games), None);

        fs::create_dir_all(&own).unwrap();
        assert_eq!(corrected_config_dir(&game, &my_games), Some(own.clone()));

        game.config_dir = my_games.join("Chosen by hand");
        assert_eq!(corrected_config_dir(&game, &my_games), None);

        game.store = Store::Steam;
        game.config_dir = shared;
        assert_eq!(corrected_config_dir(&game, &my_games), None);
    }

    #[test]
    fn adding_an_install_stores_each_edition_once() {
        let bench = Bench::new(Edition::Wotc);
        let install = FoundInstall {
            store: Store::Epic,
            root: bench.game.root.clone(),
            editions: vec![],
            workshop_dir: None,
            prefix: None,
        };
        let games = bench.app.add_install(&install).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, bench.game.id);
        assert_eq!(bench.app.games().unwrap().len(), 1);
    }

    #[test]
    fn a_wine_copy_moves_to_the_settings_folder_the_game_made() {
        let bench = Bench::new(Edition::Wotc);
        bench.app.remove_game(bench.game.id).unwrap();
        let prefix = bench.fake.folder.path().join("Games/Heroic/Prefixes/XCOM 2");
        fs::create_dir_all(prefix.join("drive_c/users/Public/Documents")).unwrap();
        let install = FoundInstall {
            store: Store::Gog,
            root: bench.game.root.clone(),
            editions: vec![],
            workshop_dir: None,
            prefix: Some(prefix.clone()),
        };
        let game = bench.app.add_install(&install).unwrap().remove(0);
        assert!(game.config_dir.starts_with(prefix.join("drive_c/users/steamuser")));

        let real = prefix.join("drive_c/users/me/Documents/My Games/XCOM2 War of the Chosen/XComGame/Config");
        fs::create_dir_all(&real).unwrap();
        assert_eq!(bench.app.folders(game.id).unwrap().config_dir, real);
        assert_eq!(bench.app.games().unwrap()[0].config_dir, real);
    }

    #[test]
    fn a_copy_in_a_wine_prefix_keeps_its_settings_there() {
        let bench = Bench::new(Edition::Wotc);
        bench.app.remove_game(bench.game.id).unwrap();
        let prefix = bench.fake.folder.path().join("compatdata/268500/pfx");
        let install = FoundInstall {
            store: Store::Steam,
            root: bench.game.root.clone(),
            editions: vec![],
            workshop_dir: None,
            prefix: Some(prefix.clone()),
        };
        let games = bench.app.add_install(&install).unwrap();
        assert_eq!(
            games[0].config_dir,
            prefix.join("drive_c/users/steamuser/Documents/My Games/XCOM2 War of the Chosen/XComGame/Config")
        );
        assert_eq!(games[0].prefix, Some(prefix));
    }

    #[test]
    fn folders_report_what_is_missing_and_can_be_created() {
        let bench = Bench::new(Edition::Wotc);
        let extra = bench.fake.folder.path().join("More");
        bench.app.add_mod_root(bench.game.id, &extra).unwrap();
        let folders = bench.app.folders(bench.game.id).unwrap();
        assert!(folders.exe_found && folders.mod_roots[0].exists && !folders.mod_roots[1].exists);

        bench.app.create_mod_root(bench.game.id, &extra).unwrap();
        assert!(extra.is_dir());
        assert!(bench.app.create_mod_root(bench.game.id, bench.fake.folder.path()).is_err());
        let game = bench.app.remove_mod_root(bench.game.id, &extra).unwrap();
        assert_eq!(game.mod_roots.len(), 1);
    }

    #[test]
    fn the_write_test_reports_each_file_and_setup_makes_the_default_profile() {
        let bench = Bench::new(Edition::Wotc);
        fs::write(bench.game.default_mod_options(), "[Engine.XComModOptions]\r\n+ActiveMods=\"A\"\r\n")
            .unwrap();
        let tests = bench.app.test_writing(bench.game.id).unwrap();
        assert!(tests.user.error.is_none() && tests.default.error.is_none());

        bench.app.finish_setup().unwrap();
        let settings = bench.app.settings().unwrap();
        assert!(settings.setup_done);
        assert_eq!(settings.active_game, Some(bench.game.id));
        assert_eq!(bench.app.storage.active_profile(bench.game.id).unwrap().unwrap().mods, ["A"]);
    }
}
