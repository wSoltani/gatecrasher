//! Finds the mods inside an unpacked archive or a folder, and moves mod folders around.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::archive::{Progress, write_file};
use crate::error::{Error, Result};
use crate::library::folder_size;
use crate::modinfo::{self, ModInfo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub info: ModInfo,
    pub folder: PathBuf,
    pub size: u64,
}

impl Candidate {
    pub fn folder_name(&self) -> String {
        self.folder.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// The Workshop ID from the descriptor, or from a GGNetwork-style `<id>_<name>` folder.
    pub fn workshop_id(&self) -> Option<u64> {
        self.info.workshop_id.or_else(|| leading_id(&self.folder_name()))
    }
}

/// The number a name starts with, when it is long enough to be a Workshop ID.
pub fn leading_id(name: &str) -> Option<u64> {
    let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
    (digits.len() >= 8).then(|| digits.parse().ok()).flatten()
}

/// Every folder under `root` that holds a `.XComMod` file, outermost first.
pub fn find_mods(root: &Path) -> Vec<Candidate> {
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut walker = WalkDir::new(root).max_depth(6).sort_by_file_name().into_iter();
    while let Some(Ok(entry)) = walker.next() {
        let descriptor = entry.file_type().is_file() && modinfo::is_descriptor(entry.path());
        if let Some(folder) =
            entry.path().parent().filter(|folder| descriptor && !folders.iter().any(|known| known == folder))
        {
            folders.push(folder.to_owned());
        }
    }
    folders.sort();
    let mut outermost: Vec<PathBuf> = Vec::new();
    for folder in folders {
        if !outermost.iter().any(|known| folder.starts_with(known)) {
            outermost.push(folder);
        }
    }
    outermost
        .into_iter()
        .filter_map(|folder| {
            let info = ModInfo::read(&folder).ok()?;
            Some(Candidate { size: folder_size(&folder), info, folder })
        })
        .collect()
}

/// What is left of `path` below `folder`, whatever the letter case of the folder's name.
pub fn below(path: &Path, folder: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    for wanted in folder.components() {
        let part = parts.next()?;
        if !part.as_os_str().eq_ignore_ascii_case(wanted.as_os_str()) {
            return None;
        }
    }
    Some(parts.as_path().to_owned())
}

pub fn copy_file(from: &Path, to: &Path, progress: &Progress) -> Result<()> {
    let mut file = File::open(from).map_err(Error::io("read", from))?;
    write_file(&mut file, to, progress)
}

pub fn copy_folder(from: &Path, to: &Path, progress: &Progress) -> Result<()> {
    for entry in WalkDir::new(from).into_iter().flatten() {
        let target = to.join(entry.path().strip_prefix(from).unwrap_or(entry.path()));
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(Error::io("create", &target))?;
        } else if entry.file_type().is_file() {
            copy_file(entry.path(), &target, progress)?;
        }
    }
    Ok(())
}

/// Moves a folder, copying when the target is on another drive.
pub fn move_folder(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(Error::io("create", parent))?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if let Err(error) = copy_folder(from, to, &Progress::silent()) {
        let _ = fs::remove_dir_all(to);
        return Err(error);
    }
    fs::remove_dir_all(from).map_err(Error::io("remove", from))
}

/// `wanted`, or `wanted (2)` and so on when something is already there.
pub fn free_path(wanted: &Path) -> PathBuf {
    if !wanted.exists() {
        return wanted.to_owned();
    }
    let name = wanted.file_name().unwrap_or_default().to_string_lossy();
    (2..)
        .map(|number| wanted.with_file_name(format!("{name} ({number})")))
        .find(|candidate| !candidate.exists())
        .expect("an unused name exists")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor(folder: &Path, dlc_name: &str, body: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(format!("{dlc_name}.XComMod")), format!("[mod]\n{body}\n")).unwrap();
    }

    #[test]
    fn finds_mods_at_any_depth_but_not_inside_each_other() {
        let root = tempfile::tempdir().unwrap();
        descriptor(
            &root.path().join("1134256495_highlander"),
            "X2WOTCCommunityHighlander",
            "Title=Highlander",
        );
        descriptor(&root.path().join("pack/mods/Second"), "Second", "publishedFileId=42");
        descriptor(&root.path().join("pack/mods/Second/Src/Nested"), "Nested", "");

        let found = find_mods(root.path());
        assert_eq!(
            found.iter().map(|mod_| mod_.info.dlc_name.as_str()).collect::<Vec<_>>(),
            ["X2WOTCCommunityHighlander", "Second"]
        );
        assert_eq!(found[0].workshop_id(), Some(1_134_256_495));
        assert_eq!(found[0].folder_name(), "1134256495_highlander");
        assert_eq!(found[1].workshop_id(), Some(42));
    }

    #[test]
    fn a_mod_at_the_root_of_the_archive_is_found() {
        let root = tempfile::tempdir().unwrap();
        descriptor(root.path(), "Loose", "");
        assert_eq!(find_mods(root.path()).len(), 1);
    }

    #[test]
    fn moves_folders_and_finds_free_names() {
        let root = tempfile::tempdir().unwrap();
        let from = root.path().join("from");
        descriptor(&from.join("inner"), "A", "");
        let to = root.path().join("deep/to");
        move_folder(&from, &to).unwrap();
        assert!(!from.exists() && to.join("inner/A.XComMod").is_file());
        assert_eq!(free_path(&to), root.path().join("deep/to (2)"));
        assert_eq!(leading_id("123_short"), None);
    }

    #[test]
    fn finds_what_is_below_a_folder_in_any_letter_case() {
        assert_eq!(
            below(Path::new("Pack/Mod/Config/a.ini"), Path::new("pack/MOD")),
            Some("Config/a.ini".into())
        );
        assert_eq!(below(Path::new("Mod/a.ini"), Path::new("")), Some("Mod/a.ini".into()));
        assert_eq!(below(Path::new("Other/a.ini"), Path::new("Mod")), None);
        assert_eq!(below(Path::new("Mod"), Path::new("Mod/Config")), None);
    }
}
