//! Reads the archive formats mods are shared in.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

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

/// A file inside an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub size: u64,
}

/// Counts the bytes a long job has written and carries the request to stop it.
pub struct Progress {
    done: AtomicU64,
    told: AtomicU64,
    step: u64,
    stop: Arc<AtomicBool>,
    tell: Box<dyn Fn(u64) + Send + Sync>,
}

impl Progress {
    /// `tell` hears the count about two hundred times on the way to `total`.
    pub fn new(total: u64, stop: Arc<AtomicBool>, tell: impl Fn(u64) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            done: AtomicU64::new(0),
            told: AtomicU64::new(0),
            step: (total / 200).max(1),
            stop,
            tell: Box::new(tell),
        })
    }

    pub fn silent() -> Arc<Self> {
        Self::new(0, Arc::default(), |_| {})
    }

    pub fn add(&self, bytes: u64) -> Result<()> {
        if self.stopped() {
            return Err(Error::Cancelled);
        }
        let done = self.done.fetch_add(bytes, Ordering::Relaxed) + bytes;
        if done - self.told.load(Ordering::Relaxed) >= self.step {
            self.told.store(done, Ordering::Relaxed);
            (self.tell)(done);
        }
        Ok(())
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// Writes everything `from` holds into a new file.
pub fn write_file(from: &mut dyn Read, to: &Path, progress: &Progress) -> Result<()> {
    let mut file = create(to)?;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = from.read(&mut buffer).map_err(|error| failed(&error))?;
        if read == 0 {
            return Ok(());
        }
        file.write_all(&buffer[..read]).map_err(Error::io("write", to))?;
        progress.add(read as u64)?;
    }
}

fn create(file: &Path) -> Result<File> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(Error::io("create", parent))?;
    }
    File::create(file).map_err(Error::io("write", file))
}

fn failed(error: &dyn std::fmt::Display) -> Error {
    Error::Archive(error.to_string())
}

fn format_of(archive: &Path) -> Result<Format> {
    Format::of(archive).ok_or_else(|| Error::Archive("not a zip, 7z or rar file".into()))
}

/// A path from an archive, kept only when it stays inside the folder it is unpacked into.
fn safe_path(name: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    for part in name.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".") {
        if part == ".." || part.contains(':') {
            return None;
        }
        path.push(part);
    }
    (!path.as_os_str().is_empty()).then_some(path)
}

fn open_zip(archive: &Path) -> Result<zip::ZipArchive<File>> {
    let file = File::open(archive).map_err(Error::io("open", archive))?;
    zip::ZipArchive::new(file).map_err(|error| failed(&error))
}

fn open_7z(archive: &Path) -> Result<sevenz_rust2::ArchiveReader<File>> {
    sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty())
        .map_err(|error| failed(&error))
}

fn path_in_7z(entry: &sevenz_rust2::ArchiveEntry) -> Option<PathBuf> {
    (!entry.is_directory()).then(|| safe_path(entry.name())).flatten()
}

fn open_rar(archive: &Path) -> Result<(rars::Archive, Option<rars::filename::LegacyNameEncoding>)> {
    let rar = rars::ArchiveReader::read_path(archive).map_err(|error| failed(&error))?;
    let encoding = rar.detect_legacy_name_encoding();
    Ok((rar, encoding))
}

fn path_in_rar(
    member: &rars::ArchiveMember,
    encoding: Option<rars::filename::LegacyNameEncoding>,
) -> Option<PathBuf> {
    let file = !member.meta.is_directory && !member.meta.is_redirection;
    let name = member.decoded_name(encoding).ok().filter(|_| file)?;
    safe_path(&String::from_utf8_lossy(&name))
}

/// The files in an archive, read from its index without unpacking anything.
pub fn files(archive: &Path) -> Result<Vec<Entry>> {
    Ok(match format_of(archive)? {
        Format::Zip => {
            let mut zip = open_zip(archive)?;
            (0..zip.len())
                .filter_map(|index| {
                    let file = zip.by_index_raw(index).ok().filter(zip::read::ZipFile::is_file)?;
                    Some(Entry { path: file.enclosed_name()?, size: file.size() })
                })
                .collect()
        }
        Format::SevenZip => open_7z(archive)?
            .archive()
            .files
            .iter()
            .filter_map(|entry| Some(Entry { path: path_in_7z(entry)?, size: entry.size() }))
            .collect(),
        Format::Rar => {
            let (rar, encoding) = open_rar(archive)?;
            rar.members()
                .filter_map(|member| {
                    Some(Entry { path: path_in_rar(&member, encoding)?, size: member.meta.unpacked_size })
                })
                .collect()
        }
    })
}

/// Unpacks the files `place` gives a place to, and leaves the rest of the archive alone.
pub fn unpack(
    archive: &Path,
    place: &dyn Fn(&Path) -> Option<PathBuf>,
    progress: &Arc<Progress>,
) -> Result<()> {
    let outcome = match format_of(archive)? {
        Format::Zip => unpack_zip(archive, place, progress),
        Format::SevenZip => unpack_7z(archive, place, progress),
        Format::Rar => unpack_rar(archive, place, progress),
    };
    if progress.stopped() { Err(Error::Cancelled) } else { outcome }
}

fn unpack_zip(archive: &Path, place: &dyn Fn(&Path) -> Option<PathBuf>, progress: &Progress) -> Result<()> {
    let mut zip = open_zip(archive)?;
    for index in 0..zip.len() {
        let target = zip
            .by_index_raw(index)
            .ok()
            .filter(zip::read::ZipFile::is_file)
            .and_then(|file| file.enclosed_name())
            .and_then(|path| place(&path));
        if let Some(target) = target {
            let mut file = zip.by_index(index).map_err(|error| failed(&error))?;
            write_file(&mut file, &target, progress)?;
        }
    }
    Ok(())
}

/// 7z and rar files are read front to back, so the work stops once the last wanted file is out.
fn unpack_7z(archive: &Path, place: &dyn Fn(&Path) -> Option<PathBuf>, progress: &Progress) -> Result<()> {
    use sevenz_rust2::EntryDecision;

    let mut reader = open_7z(archive)?;
    let target_of = |entry: &sevenz_rust2::ArchiveEntry| path_in_7z(entry).and_then(|path| place(&path));
    let mut left = reader.archive().files.iter().filter(|entry| target_of(entry).is_some()).count();
    let mut failure = None;
    let outcome = reader.for_each_entries_with_decision(|entry, data| {
        if left == 0 {
            return Ok(EntryDecision::Stop);
        }
        let Some(target) = target_of(entry) else { return Ok(EntryDecision::Continue) };
        left -= 1;
        Ok(match write_file(data, &target, progress) {
            Ok(()) => EntryDecision::Continue,
            Err(error) => {
                failure = Some(error);
                EntryDecision::Stop
            }
        })
    });
    match failure {
        Some(error) => Err(error),
        None => outcome.map_err(|error| failed(&error)),
    }
}

/// A file that counts what is written to it.
struct Counted {
    file: File,
    progress: Arc<Progress>,
}

impl Write for Counted {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.file.write(bytes)?;
        self.progress.add(written as u64).map_err(io::Error::other)?;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn unpack_rar(
    archive: &Path,
    place: &dyn Fn(&Path) -> Option<PathBuf>,
    progress: &Arc<Progress>,
) -> Result<()> {
    use rars::ExtractionDecision;

    let (rar, encoding) = open_rar(archive)?;
    let solid = rar.has_solid_flag();
    let target_of =
        |member: &rars::ArchiveMember| path_in_rar(member, encoding).and_then(|path| place(&path));
    let mut left = rar.members().filter(|member| target_of(member).is_some()).count();
    let mut failure = None;
    let outcome = rar.extract_with_control(rars::ArchiveReadOptions::new(), |member| {
        if left == 0 {
            return Ok(ExtractionDecision::Stop);
        }
        let Some(target) = target_of(member) else {
            // A solid archive can't pass over a file: later files are packed against it.
            let passed = if solid {
                ExtractionDecision::Extract(Box::new(io::sink()))
            } else {
                ExtractionDecision::Skip
            };
            return Ok(passed);
        };
        left -= 1;
        Ok(match create(&target) {
            Ok(file) => {
                ExtractionDecision::Extract(Box::new(Counted { file, progress: Arc::clone(progress) }))
            }
            Err(error) => {
                failure = Some(error);
                ExtractionDecision::Stop
            }
        })
    });
    match failure {
        Some(error) => Err(error),
        None => outcome.map(drop).map_err(|error| failed(&error)),
    }
}

#[cfg(test)]
pub(crate) mod tests {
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

    pub fn seven_zip_of(folder: &Path, files: &[(&str, &str)]) -> PathBuf {
        let tree = tempfile::tempdir().unwrap();
        for (name, contents) in files {
            let file = tree.path().join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, contents).unwrap();
        }
        let path = folder.join("mod.7z");
        sevenz_rust2::compress_to_path(tree.path(), &path).unwrap();
        path
    }

    pub fn rar_of(folder: &Path, files: &[(&str, &str)]) -> PathBuf {
        rar(&folder.join("mod.rar"), files, false)
    }

    fn rar(path: &Path, files: &[(&str, &str)], solid: bool) -> PathBuf {
        let mut rar = rars::builder::Builder::new(rars::version::ArchiveVersion::Rar50).solid(solid);
        for (name, contents) in files {
            rar.add_bytes(name.as_bytes().to_vec(), contents.as_bytes().to_vec(), None, None).unwrap();
        }
        rar.write_to_path(path, None).unwrap();
        path.to_owned()
    }

    const FILES: [(&str, &str); 3] = [
        ("Mod/Config/XComGame.ini", "[Mod]\n"),
        ("Mod/Content/Big.upk", "a package that is not looked at before the install"),
        ("Mod/Mod.XComMod", "[mod]"),
    ];

    fn every_format(folder: &Path) -> [PathBuf; 4] {
        [
            zip_of(folder, &FILES),
            seven_zip_of(folder, &FILES),
            rar_of(folder, &FILES),
            rar(&folder.join("solid.rar"), &FILES, true),
        ]
    }

    #[test]
    fn lists_an_archive_and_unpacks_only_the_chosen_files() {
        let folder = tempfile::tempdir().unwrap();
        for (number, archive) in every_format(folder.path()).iter().enumerate() {
            let mut listed = files(archive).unwrap();
            listed.sort_by(|a, b| a.path.cmp(&b.path));
            let expected: Vec<Entry> = FILES
                .iter()
                .map(|(name, text)| Entry { path: name.into(), size: text.len() as u64 })
                .collect();
            assert_eq!(listed, expected, "{}", archive.display());

            let out = folder.path().join(format!("out{number}"));
            let descriptor =
                |file: &Path| file.extension().is_some_and(|ext| ext == "XComMod").then(|| out.join(file));
            unpack(archive, &descriptor, &Progress::silent()).unwrap();
            assert_eq!(fs::read_to_string(out.join("Mod/Mod.XComMod")).unwrap(), "[mod]");
            assert!(!out.join("Mod/Content").exists() && !out.join("Mod/Config").exists());

            unpack(archive, &|file| Some(out.join(file)), &Progress::silent()).unwrap();
            for (name, text) in FILES {
                assert_eq!(fs::read_to_string(out.join(name)).unwrap(), text, "{}", archive.display());
            }
        }
    }

    #[test]
    fn stops_when_asked_and_counts_what_it_wrote() {
        let folder = tempfile::tempdir().unwrap();
        for archive in every_format(folder.path()) {
            let out = tempfile::tempdir().unwrap();
            let heard = Arc::new(AtomicU64::new(0));
            let counted = Arc::clone(&heard);
            let progress =
                Progress::new(0, Arc::default(), move |done| counted.store(done, Ordering::Relaxed));
            unpack(&archive, &|file| Some(out.path().join(file)), &progress).unwrap();
            let total: usize = FILES.iter().map(|(_, text)| text.len()).sum();
            assert_eq!(heard.load(Ordering::Relaxed), total as u64);

            let stop = Arc::new(AtomicBool::new(false));
            let asked = Arc::clone(&stop);
            let progress = Progress::new(0, stop, move |_| asked.store(true, Ordering::Relaxed));
            let stopped = unpack(&archive, &|file| Some(out.path().join(file)), &progress);
            assert!(matches!(stopped, Err(Error::Cancelled)), "{}", archive.display());
        }
    }

    #[test]
    fn refuses_other_files_and_paths_that_leave_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let text = folder.path().join("notes.txt");
        fs::write(&text, "hello").unwrap();
        assert!(matches!(files(&text), Err(Error::Archive(_))));
        let broken = folder.path().join("broken.zip");
        fs::write(&broken, "PK not really").unwrap();
        assert!(matches!(files(&broken), Err(Error::Archive(_))));
        assert!(matches!(unpack(&broken, &|_| None, &Progress::silent()), Err(Error::Archive(_))));

        assert_eq!(safe_path("Mod\\Config/./a.ini"), Some("Mod/Config/a.ini".into()));
        assert_eq!(safe_path("/Mod/a.ini"), Some("Mod/a.ini".into()));
        assert_eq!(safe_path("Mod/../../a.ini"), None);
        assert_eq!(safe_path("C:\\Windows\\a.ini"), None);
        assert_eq!(safe_path(""), None);
    }
}
