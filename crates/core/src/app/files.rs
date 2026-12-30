use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use super::App;
use crate::error::{Error, Result};
use crate::game::Game;
use crate::modinfo::ModInfo;
use crate::storage::{Activity, Backup, Change, Recycled};
use crate::text::{self, Encoding};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFile {
    pub text: String,
    /// The file as it was before Gatecrasher first changed it is kept and can be restored.
    pub can_restore: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    #[serde(flatten)]
    pub backup: Backup,
    pub file_name: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageSummary {
    pub archives: usize,
    pub archive_bytes: u64,
    pub recycled: Vec<Recycled>,
    pub recycled_bytes: u64,
}

/// A config file of a mod, checked to be an ini inside that mod's folder.
fn config_path(game: &Game, key: &str, file: &str) -> Result<PathBuf> {
    let folder = PathBuf::from(key);
    let in_game = game.mod_roots.iter().any(|root| folder.parent() == Some(root.path.as_path()));
    let relative = Path::new(file);
    let plain = relative.components().all(|part| matches!(part, Component::Normal(_)));
    let ini = relative.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("ini"));
    if in_game && plain && ini {
        Ok(folder.join(relative))
    } else {
        Err(Error::Invalid(format!("{file} is not a config file of this mod")))
    }
}

impl App {
    fn pristine(&self, file: &Path) -> Result<Option<Backup>> {
        Ok(self
            .storage
            .backups()?
            .into_iter()
            .find(|backup| backup.pristine && backup.original == file && backup.stored.is_file()))
    }

    pub fn read_config(&self, game_id: i64, key: &str, file: &str) -> Result<ConfigFile> {
        let path = config_path(&self.storage.game(game_id)?, key, file)?;
        Ok(ConfigFile { text: text::read(&path)?.text, can_restore: self.pristine(&path)?.is_some() })
    }

    /// Saves an edited config file. The first save keeps the untouched file for Restore default.
    pub fn write_config(&self, game_id: i64, key: &str, file: &str, contents: &str) -> Result<ConfigFile> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let path = config_path(&game, key, file)?;
        let first_change = self.pristine(&path)?.is_none();
        let backup = self.back_up(Some(game_id), &path, first_change)?;
        let encoding = match text::read(&path)?.encoding {
            Encoding::Utf8 | Encoding::Windows1252 if !contents.is_ascii() => Encoding::Utf16Le,
            encoding => encoding,
        };
        text::write(&path, contents, encoding)?;
        let title = ModInfo::read(Path::new(key))?.title;
        self.log(&game, Change::ConfigSaved { file: file.to_owned(), title }, None, backup)?;
        self.read_config(game_id, key, file)
    }

    pub fn restore_config(&self, game_id: i64, key: &str, file: &str) -> Result<ConfigFile> {
        let _writing = self.exclusive()?;
        let game = self.storage.game(game_id)?;
        let path = config_path(&game, key, file)?;
        let pristine =
            self.pristine(&path)?.ok_or_else(|| Error::NotFound("The original of this file".into()))?;
        let backup = self.back_up(Some(game_id), &path, false)?;
        fs::copy(&pristine.stored, &path).map_err(Error::io("restore", &path))?;
        let title = ModInfo::read(Path::new(key))?.title;
        self.log(&game, Change::ConfigRestored { file: file.to_owned(), title }, None, backup)?;
        self.read_config(game_id, key, file)
    }

    /// Activity entries, newest first, older than `before`.
    pub fn activity(&self, before: Option<i64>, limit: u32) -> Result<Vec<Activity>> {
        self.storage.activity(before, limit)
    }

    pub fn backups(&self) -> Result<Vec<BackupEntry>> {
        Ok(self
            .storage
            .backups()?
            .into_iter()
            .filter(|backup| backup.stored.is_file())
            .map(|backup| BackupEntry {
                file_name: backup.original.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                size: fs::metadata(&backup.stored).map_or(0, |meta| meta.len()),
                backup,
            })
            .collect())
    }

    /// Puts a backed-up file back, after backing up the one it replaces.
    pub fn restore_backup(&self, backup_id: i64) -> Result<()> {
        let _writing = self.exclusive()?;
        let backup = self
            .storage
            .backups()?
            .into_iter()
            .find(|backup| backup.id == backup_id)
            .ok_or_else(|| Error::NotFound("That backup".into()))?;
        let replaced = self.back_up(backup.game_id, &backup.original, false)?;
        fs::copy(&backup.stored, &backup.original).map_err(Error::io("restore", &backup.original))?;
        let file = backup.original.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.storage.log(backup.game_id, &Change::BackupRestored { file }, None, replaced)?;
        Ok(())
    }

    pub fn storage_summary(&self) -> Result<StorageSummary> {
        let archives: Vec<_> =
            self.storage.archives()?.into_iter().filter(|archive| archive.stored.is_file()).collect();
        let mut files: Vec<(&Path, u64)> =
            archives.iter().map(|archive| (archive.stored.as_path(), archive.size)).collect();
        files.sort();
        files.dedup();
        let recycled = self.storage.recycled()?;
        Ok(StorageSummary {
            archives: files.len(),
            archive_bytes: files.iter().map(|(_, size)| size).sum(),
            recycled_bytes: recycled.iter().map(|item| item.size).sum(),
            recycled,
        })
    }

    /// Deletes every kept archive. Mods installed from them stay installed.
    pub fn clean_archives(&self) -> Result<StorageSummary> {
        for archive in self.storage.archives()? {
            let _ = fs::remove_file(&archive.stored);
            self.storage.delete_archive(archive.id)?;
        }
        self.storage_summary()
    }

    pub fn restore_recycled(&self, id: i64) -> Result<StorageSummary> {
        let _writing = self.exclusive()?;
        if let Some(item) = self.put_back(id)? {
            self.storage.log(item.game_id, &Change::Restored { mods: vec![item.title] }, None, None)?;
        }
        self.storage_summary()
    }

    /// Deletes everything in the recycle area for good.
    pub fn empty_recycle(&self) -> Result<StorageSummary> {
        let recycled = self.storage.recycled()?;
        for item in &recycled {
            let holder = item
                .stored
                .parent()
                .filter(|holder| holder.starts_with(self.dirs.recycle()))
                .unwrap_or(&item.stored);
            let _ = fs::remove_dir_all(holder);
            self.storage.delete_recycled(item.id)?;
        }
        if !recycled.is_empty() {
            let bytes = recycled.iter().map(|item| item.size).sum();
            self.storage.log(None, &Change::RecycleEmptied { mods: recycled.len(), bytes }, None, None)?;
        }
        self.storage_summary()
    }

    /// A plain-text summary for bug reports: versions, stores and folders, no file contents.
    pub fn diagnostics(&self, app_version: &str) -> Result<String> {
        let home = dirs::home_dir();
        let tidy = |path: &Path| match home.as_deref().and_then(|home| path.strip_prefix(home).ok()) {
            Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
            None => path.display().to_string(),
        };
        let mut report = format!(
            "Gatecrasher {app_version}\nSystem: {} {}\n",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        for game in self.storage.games()? {
            let mods = crate::library::mod_folders(&game.mod_roots).len();
            let on = crate::modlist::read_enabled(&game).map_or(0, |enabled| enabled.len());
            report += &format!(
                "\n{:?} {:?}\n  Game folder: {}\n  Config folder: {}\n  Writes to: {}\n  Starts: {:?}\n  Mods: {mods} installed, {on} on\n",
                game.store,
                game.edition,
                tidy(&game.game_dir()),
                tidy(&game.config_dir),
                game.mod_options().file_name().unwrap_or_default().to_string_lossy(),
                game.launch_method,
            );
            if let Some(prefix) = &game.prefix {
                report += &format!("  Wine prefix: {}\n", tidy(prefix));
            }
            for root in &game.mod_roots {
                report += &format!("  Mod folder: {} ({:?})\n", tidy(&root.path), root.kind);
            }
        }
        Ok(report)
    }

    /// Writes the diagnostics and the whole log into one file to attach to a bug report.
    pub fn save_logs(&self, app_version: &str, log: &Path, file: &Path) -> Result<()> {
        let mut log = match fs::read(log) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(Error::io("read", log)(error)),
        };
        if let Some(home) = dirs::home_dir() {
            log = log.replace(&*home.to_string_lossy(), "~");
        }
        let report = format!("{}\nLog\n{log}", self.diagnostics(app_version)?);
        fs::write(file, report).map_err(Error::io("write", file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Bench;
    use crate::game::Edition;

    #[test]
    fn saved_logs_hold_the_diagnostics_and_the_log_without_the_home_folder() {
        let bench = Bench::new(Edition::Wotc);
        let folder = bench.fake.folder.path();
        let (log, file) = (folder.join("app.log"), folder.join("saved.txt"));
        let home = dirs::home_dir().unwrap();
        fs::write(&log, format!("[WARN] {}", home.join("Mods").display())).unwrap();
        bench.app.save_logs("1.2.3", &log, &file).unwrap();
        let saved = fs::read_to_string(&file).unwrap();
        assert!(saved.starts_with("Gatecrasher 1.2.3\n"));
        assert!(saved.ends_with(&format!("\nLog\n[WARN] ~{}Mods", std::path::MAIN_SEPARATOR)), "{saved}");

        bench.app.save_logs("1.2.3", &folder.join("none.log"), &file).unwrap();
    }

    #[test]
    fn config_edits_keep_the_original_for_restore_default() {
        let bench = Bench::new(Edition::Wotc);
        let folder = bench.fake.add_mod("A", "Title=Mod A");
        fs::write(folder.join("Config/XComGame.ini"), "[A]\r\nValue=1\r\n").unwrap();
        let (key, file) = (bench.key("A"), "Config/XComGame.ini");

        assert!(!bench.app.read_config(bench.game.id, &key, file).unwrap().can_restore);
        bench.app.write_config(bench.game.id, &key, file, "[A]\r\nValue=2\r\n").unwrap();
        let edited = bench.app.write_config(bench.game.id, &key, file, "[A]\r\nValue=3 é\r\n").unwrap();
        assert!(edited.can_restore);
        assert_eq!(edited.text, "[A]\r\nValue=3 é\r\n");

        let restored = bench.app.restore_config(bench.game.id, &key, file).unwrap();
        assert_eq!(restored.text, "[A]\r\nValue=1\r\n");
        assert_eq!(bench.app.backups().unwrap().len(), 3);
        assert!(bench.app.read_config(bench.game.id, &key, "../XComModOptions.ini").is_err());
        assert!(bench.app.read_config(bench.game.id, &key, "A.XComMod").is_err());
    }

    #[test]
    fn old_backups_are_pruned_and_any_backup_can_be_restored() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "RequiresXPACK=true");
        let mut settings = bench.app.settings().unwrap();
        settings.backups_to_keep = 2;
        bench.app.save_settings(&settings).unwrap();
        for enabled in [true, false, true, false] {
            bench.app.set_enabled(bench.game.id, &[bench.key("A")], enabled).unwrap();
        }
        let backups = bench.app.backups().unwrap();
        assert_eq!(backups.len(), 2);
        assert_eq!(backups[0].file_name, "XComModOptions.ini");

        bench.app.restore_backup(backups[0].backup.id).unwrap();
        assert_eq!(bench.enabled(), ["A"]);
    }

    #[test]
    fn the_recycle_area_restores_and_empties() {
        let bench = Bench::new(Edition::Wotc);
        let first = bench.fake.add_mod("A", "Title=A");
        bench.fake.add_mod("B", "Title=B");
        bench.app.remove_mods(bench.game.id, &[bench.key("A"), bench.key("B")]).unwrap();
        let summary = bench.app.storage_summary().unwrap();
        assert_eq!(summary.recycled.len(), 2);
        assert!(summary.recycled_bytes > 0);

        let restore = summary.recycled.iter().find(|item| item.dlc_name == "A").unwrap().id;
        assert_eq!(bench.app.restore_recycled(restore).unwrap().recycled.len(), 1);
        assert!(first.is_dir());
        assert!(bench.app.empty_recycle().unwrap().recycled.is_empty());
        assert!(fs::read_dir(bench.app.dirs.recycle()).unwrap().next().is_none());
        assert!(bench.app.diagnostics("0.1.0").unwrap().contains("Mods: 1 installed, 0 on"));
    }
}
