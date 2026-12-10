//! Unpacks the archive formats mods are shared in.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZip,
    Rar,
}

impl Format {
    /// Recognises a format by the file's first bytes, then by its extension.
    pub fn of(file: &Path) -> Option<Self> {
        let mut magic = [0u8; 8];
        let read = File::open(file).and_then(|mut file| file.read(&mut magic)).unwrap_or(0);
        match &magic[..read] {
            [b'P', b'K', ..] => Some(Self::Zip),
            [b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C, ..] => Some(Self::SevenZip),
            [b'R', b'a', b'r', b'!', ..] => Some(Self::Rar),
            _ => match file.extension()?.to_str()?.to_ascii_lowercase().as_str() {
                "zip" => Some(Self::Zip),
                "7z" => Some(Self::SevenZip),
                "rar" => Some(Self::Rar),
                _ => None,
            },
        }
    }
}

pub fn extract(archive: &Path, into: &Path) -> Result<()> {
    let format = Format::of(archive).ok_or_else(|| Error::Archive("not a zip, 7z or rar file".into()))?;
    fs::create_dir_all(into).map_err(Error::io("create", into))?;
    let failed = |error: &dyn std::fmt::Display| Error::Archive(error.to_string());
    match format {
        Format::Zip => {
            let file = File::open(archive).map_err(Error::io("open", archive))?;
            zip::ZipArchive::new(file).and_then(|mut zip| zip.extract(into)).map_err(|error| failed(&error))
        }
        Format::SevenZip => sevenz_rust2::decompress_file(archive, into).map_err(|error| failed(&error)),
        Format::Rar => rars::ArchiveReader::read_path(archive)
            .and_then(|rar| rar.extract_to_dir(into, &rars::ExtractDirOptions::default()))
            .map(drop)
            .map_err(|error| failed(&error)),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;
    use std::path::PathBuf;

    use super::*;

    pub fn zip_of(folder: &Path, files: &[(&str, &str)]) -> PathBuf {
        let path = folder.join("mod.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name, contents) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(contents.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn extracts_a_zip_and_refuses_other_files() {
        let folder = tempfile::tempdir().unwrap();
        let zip = zip_of(folder.path(), &[("Mod/Mod.XComMod", "[mod]"), ("Mod/Config/XComGame.ini", "")]);
        let out = folder.path().join("out");
        extract(&zip, &out).unwrap();
        assert!(out.join("Mod/Mod.XComMod").is_file() && out.join("Mod/Config/XComGame.ini").is_file());

        let text = folder.path().join("notes.txt");
        fs::write(&text, "hello").unwrap();
        assert!(matches!(extract(&text, &out), Err(Error::Archive(_))));
        let broken = folder.path().join("broken.zip");
        fs::write(&broken, "PK not really").unwrap();
        assert!(matches!(extract(&broken, &out), Err(Error::Archive(_))));
    }
}
