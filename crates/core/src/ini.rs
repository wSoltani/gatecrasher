//! A line-preserving reader and writer for Unreal Engine 3 ini files.
//!
//! Only the lines Gatecrasher changes are rewritten; comments, spacing and unknown lines survive untouched.

use std::fmt;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::error::{Error, Result};
use crate::text::{self, Encoding};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    Section { name: String, raw: String },
    Entry { key: String, value: String, raw: String },
    Other(String),
}

impl Line {
    fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            return Self::Section { name: name.trim().to_owned(), raw: raw.to_owned() };
        }
        match trimmed.split_once('=') {
            Some((key, value)) if !trimmed.starts_with(';') && !key.trim().is_empty() => Self::Entry {
                key: key.trim().to_owned(),
                value: value.trim().to_owned(),
                raw: raw.to_owned(),
            },
            _ => Self::Other(raw.to_owned()),
        }
    }

    fn entry(key: &str, value: &str) -> Self {
        Self::Entry { key: key.to_owned(), value: value.to_owned(), raw: format!("{key}={value}") }
    }

    fn raw(&self) -> &str {
        match self {
            Self::Section { raw, .. } | Self::Entry { raw, .. } | Self::Other(raw) => raw,
        }
    }

    fn is_blank(&self) -> bool {
        matches!(self, Self::Other(raw) if raw.trim().is_empty())
    }
}

/// The key without its Unreal array operator (`+`, `.`, `-`, `!`).
pub fn bare_key(key: &str) -> &str {
    key.strip_prefix(['+', '.', '-', '!']).unwrap_or(key)
}

pub fn unquote(value: &str) -> &str {
    let value = value.trim();
    value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(value)
}

const INI_VERSION: &str = "IniVersion";

fn same(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ini {
    lines: Vec<Line>,
    newline: &'static str,
}

impl Default for Ini {
    fn default() -> Self {
        Self { lines: Vec::new(), newline: "\r\n" }
    }
}

impl fmt::Display for Ini {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                out.write_str(self.newline)?;
            }
            out.write_str(line.raw())?;
        }
        Ok(())
    }
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        let newline = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
        let lines =
            text.split('\n').map(|line| Line::parse(line.strip_suffix('\r').unwrap_or(line))).collect();
        Self { lines, newline }
    }

    pub fn sections(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().filter_map(|line| match line {
            Line::Section { name, .. } => Some(name.as_str()),
            _ => None,
        })
    }

    /// Every `(section, key, value)` in file order, keys keeping their operator.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        let mut section = "";
        self.lines.iter().filter_map(move |line| match line {
            Line::Section { name, .. } => {
                section = name;
                None
            }
            Line::Entry { key, value, .. } => Some((section, key.as_str(), value.as_str())),
            Line::Other(_) => None,
        })
    }

    /// Values a key adds or sets in a section, in order, with surrounding quotes removed.
    pub fn values(&self, section: &str, key: &str) -> Vec<String> {
        self.entries()
            .filter(|(in_section, entry_key, _)| {
                same(in_section, section)
                    && !entry_key.starts_with(['-', '!'])
                    && same(bare_key(entry_key), key)
            })
            .map(|(_, _, value)| unquote(value).to_owned())
            .collect()
    }

    pub fn value(&self, section: &str, key: &str) -> Option<String> {
        self.values(section, key).pop()
    }

    fn section_range(&self, section: &str) -> Option<(usize, usize)> {
        let start = self
            .lines
            .iter()
            .position(|line| matches!(line, Line::Section { name, .. } if same(name, section)))?;
        let end = self.lines[start + 1..]
            .iter()
            .position(|line| matches!(line, Line::Section { .. }))
            .map_or(self.lines.len(), |offset| start + 1 + offset);
        Some((start, end))
    }

    /// Replaces every line of `key` in `section` with one `written_key=value` line per value.
    ///
    /// New lines go where the first old one was, or at the end of the section, which is created when missing.
    pub fn set_values<S: AsRef<str>>(&mut self, section: &str, key: &str, written_key: &str, values: &[S]) {
        let (start, mut end) = self.section_range(section).unwrap_or_else(|| self.push_section(section));
        let mut insert_at = None;
        let mut index = start + 1;
        while index < end {
            if matches!(&self.lines[index], Line::Entry { key: existing, .. } if same(bare_key(existing), key))
            {
                self.lines.remove(index);
                insert_at.get_or_insert(index);
                end -= 1;
            } else {
                index += 1;
            }
        }
        let insert_at = insert_at.unwrap_or_else(|| {
            let trailing_blank =
                self.lines[start + 1..end].iter().rev().take_while(|line| line.is_blank()).count();
            end - trailing_blank
        });
        let entries = values.iter().map(|value| Line::entry(written_key, value.as_ref()));
        self.lines.splice(insert_at..insert_at, entries);
    }

    pub fn remove_key(&mut self, section: &str, key: &str) -> bool {
        let Some((start, end)) = self.section_range(section) else { return false };
        let before = self.lines.len();
        let mut index = start;
        self.lines.retain(|line| {
            index += 1;
            let inside = index - 1 > start && index - 1 < end;
            !(inside && matches!(line, Line::Entry { key: existing, .. } if same(bare_key(existing), key)))
        });
        self.lines.len() != before
    }

    fn push_section(&mut self, section: &str) -> (usize, usize) {
        while self.lines.last().is_some_and(Line::is_blank) {
            self.lines.pop();
        }
        if !self.lines.is_empty() {
            self.lines.push(Line::Other(String::new()));
        }
        self.lines.push(Line::Section { name: section.to_owned(), raw: format!("[{section}]") });
        let start = self.lines.len() - 1;
        self.lines.push(Line::Other(String::new()));
        (start, start + 1)
    }

    /// Points the newest `[IniVersion]` stamp at `default_file`, so the game keeps this file
    /// instead of rebuilding it from its defaults.
    pub fn stamp(&mut self, default_file: &Path) {
        let Some(stamp) = modified_stamp(default_file) else { return };
        let mut stamps: Vec<String> = self
            .entries()
            .filter(|(section, ..)| same(section, INI_VERSION))
            .map(|(_, _, value)| value.to_owned())
            .collect();
        match stamps.last_mut() {
            Some(last) => *last = stamp,
            None => stamps.push(stamp),
        }
        self.set_stamps(&stamps);
    }

    fn set_stamps(&mut self, stamps: &[String]) {
        let (start, end) = self.section_range(INI_VERSION).unwrap_or_else(|| self.push_section(INI_VERSION));
        let blank_tail = self.lines[start + 1..end].iter().rev().take_while(|line| line.is_blank()).count();
        let entries = stamps.iter().enumerate().map(|(index, value)| Line::entry(&index.to_string(), value));
        self.lines.splice(start + 1..end - blank_tail, entries);
    }

    /// Builds the file the game would generate from a `Default*.ini` layered over its `BasedOn` file.
    pub fn from_default(default_file: &Path, game_dir: &Path) -> Result<Self> {
        let default = Self::parse(&text::read(default_file)?.text);
        let base_file = default
            .value("Configuration", "BasedOn")
            .map(|relative| game_dir.join("XComGame").join(relative.replace('\\', "/")))
            .filter(|file| file.is_file());

        let mut merged = Merged::default();
        if let Some(base_file) = &base_file {
            merged.load(&Self::parse(&text::read(base_file)?.text));
        }
        merged.apply(&default);

        let mut ini = merged.into_ini();
        let stamps: Vec<String> =
            base_file.as_deref().into_iter().chain([default_file]).filter_map(modified_stamp).collect();
        ini.set_stamps(&stamps);
        Ok(ini)
    }
}

fn modified_stamp(file: &Path) -> Option<String> {
    let modified = fs::metadata(file).and_then(|meta| meta.modified()).ok()?;
    let seconds = modified.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(format!("{seconds}.000000"))
}

/// Sections and entries combined the way the engine layers a default ini over its base.
#[derive(Default)]
struct Merged {
    sections: Vec<(String, Vec<(String, String)>)>,
}

impl Merged {
    fn skipped(section: &str) -> bool {
        same(section, "Configuration") || same(section, INI_VERSION)
    }

    /// Takes a base file as it is: repeated keys are arrays.
    fn load(&mut self, ini: &Ini) {
        for (section, key, value) in ini.entries().filter(|(section, ..)| !Self::skipped(section)) {
            self.section(section).push((key.to_owned(), value.replace("%GAME%", "XCom")));
        }
    }

    /// Layers a default file on top, obeying its `+`, `.`, `-` and `!` operators.
    fn apply(&mut self, ini: &Ini) {
        for (section, key, value) in ini.entries().filter(|(section, ..)| !Self::skipped(section)) {
            let value = value.replace("%GAME%", "XCom");
            let entries = self.section(section);
            let name = bare_key(key);
            match key.chars().next() {
                Some('+') if entries.iter().any(|(k, v)| same(k, name) && *v == value) => {}
                Some('+' | '.') => entries.push((name.to_owned(), value)),
                Some('-') => {
                    if let Some(found) = entries.iter().position(|(k, v)| same(k, name) && *v == value) {
                        entries.remove(found);
                    }
                }
                Some('!') => entries.retain(|(k, _)| !same(k, name)),
                _ => {
                    let first = entries.iter().position(|(k, _)| same(k, name));
                    entries.retain(|(k, _)| !same(k, name));
                    entries.insert(first.unwrap_or(entries.len()), (name.to_owned(), value));
                }
            }
        }
    }

    fn section(&mut self, name: &str) -> &mut Vec<(String, String)> {
        let index =
            self.sections.iter().position(|(existing, _)| same(existing, name)).unwrap_or_else(|| {
                self.sections.push((name.to_owned(), Vec::new()));
                self.sections.len() - 1
            });
        &mut self.sections[index].1
    }

    fn into_ini(self) -> Ini {
        let mut ini = Ini::default();
        for (name, entries) in self.sections {
            ini.lines.push(Line::Section { raw: format!("[{name}]"), name });
            ini.lines.extend(entries.iter().map(|(key, value)| Line::entry(key, value)));
            ini.lines.push(Line::Other(String::new()));
        }
        ini
    }
}

/// An ini file on disk, remembered with the encoding it was read in.
#[derive(Debug, Clone)]
pub struct IniFile {
    pub ini: Ini,
    pub encoding: Encoding,
}

impl IniFile {
    pub fn read(path: &Path) -> Result<Self> {
        let file = text::read(path)?;
        Ok(Self { ini: Ini::parse(&file.text), encoding: file.encoding })
    }

    pub fn read_or_default(path: &Path) -> Result<Self> {
        if path.is_file() { Self::read(path) } else { Ok(Self::new(Ini::default())) }
    }

    pub fn new(ini: Ini) -> Self {
        Self { ini, encoding: Encoding::Utf8 }
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        let contents = self.ini.to_string();
        let encoding = match self.encoding {
            Encoding::Utf8 | Encoding::Windows1252 if !contents.is_ascii() => Encoding::Utf16Le,
            encoding => encoding,
        };
        let read_only = fs::metadata(path).is_ok_and(|meta| meta.permissions().readonly());
        if read_only {
            return Err(Error::Io {
                action: "write",
                path: path.to_owned(),
                source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the file is read-only"),
            });
        }
        text::write(path, &contents, encoding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOD_OPTIONS: &str = "; kept comment\r\n[Engine.XComModOptions]\r\nActiveMods=\"Old\"\r\nActiveMods=\"Older\"\r\n\r\n[IniVersion]\r\n0=1.000000\r\n";

    #[test]
    fn parsing_and_printing_is_lossless() {
        for sample in [MOD_OPTIONS, "[A]\nx = 1\n\n ;c\n[B]\n+y=(a=1,b=\"2\")\n", "", "no section=1"] {
            assert_eq!(Ini::parse(sample).to_string(), sample);
        }
    }

    #[test]
    fn reads_values_ignoring_case_and_operators() {
        let ini = Ini::parse(
            "[Engine.XComModOptions]\n+ActiveMods=\"A\"\nactivemods=B\n-ActiveMods=C\n!ActiveMods=ClearArray\n",
        );
        assert_eq!(ini.values("engine.xcommodoptions", "ActiveMods"), ["A", "B"]);
    }

    #[test]
    fn replaces_a_key_in_place() {
        let mut ini = Ini::parse(MOD_OPTIONS);
        ini.set_values("Engine.XComModOptions", "ActiveMods", "ActiveMods", &["\"One\"", "\"Two\""]);
        assert_eq!(
            ini.to_string(),
            "; kept comment\r\n[Engine.XComModOptions]\r\nActiveMods=\"One\"\r\nActiveMods=\"Two\"\r\n\r\n[IniVersion]\r\n0=1.000000\r\n"
        );
    }

    #[test]
    fn adds_a_missing_key_before_the_blank_tail_and_a_missing_section_at_the_end() {
        let mut ini = Ini::parse("[A]\nx=1\n\n[B]\ny=2\n");
        ini.set_values("A", "z", "+z", &["3"]);
        ini.set_values("C", "w", "w", &["4"]);
        assert_eq!(ini.to_string(), "[A]\nx=1\n+z=3\n\n[B]\ny=2\n\n[C]\nw=4\n");
    }

    #[test]
    fn clearing_a_key_leaves_other_sections_alone() {
        let mut ini = Ini::parse("[A]\nMods=1\n[B]\nMods=2\n");
        ini.set_values::<&str>("A", "Mods", "Mods", &[]);
        assert!(ini.remove_key("B", "mods"));
        assert!(!ini.remove_key("B", "mods"));
        assert_eq!(ini.to_string(), "[A]\n[B]\n");
    }

    #[test]
    fn stamps_the_last_ini_version_with_the_default_files_time() {
        let folder = tempfile::tempdir().unwrap();
        let default_file = folder.path().join("DefaultModOptions.ini");
        fs::write(&default_file, "").unwrap();
        let expected = modified_stamp(&default_file).unwrap();

        let mut ini = Ini::parse("[IniVersion]\r\n0=5.000000\r\n1=6.000000\r\n");
        ini.stamp(&default_file);
        assert_eq!(ini.values("IniVersion", "0"), ["5.000000"]);
        assert_eq!(ini.values("IniVersion", "1"), std::slice::from_ref(&expected));

        let mut fresh = Ini::default();
        fresh.stamp(&default_file);
        assert_eq!(fresh.values("IniVersion", "0"), [expected]);
    }

    #[test]
    fn builds_a_user_file_from_its_default_and_base() {
        let game = tempfile::tempdir().unwrap();
        let config = game.path().join("XComGame/Config");
        let engine = game.path().join("Engine/Config");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&engine).unwrap();
        fs::write(
            engine.join("BaseEngine.ini"),
            "[Core.System]\nPaths=..\\..\\Engine\\Content\nPaths=base\nSavePath=..\\..\\%GAME%Game\\Save\n[Drop]\nGone=1\n",
        )
        .unwrap();
        fs::write(
            config.join("DefaultEngine.ini"),
            "[Configuration]\nBasedOn=..\\Engine\\Config\\BaseEngine.ini\n[Core.System]\n+Paths=extra\n-Paths=base\nSavePath=changed\n[Drop]\n!Gone=ClearArray\n.Twice=1\n.Twice=1\n",
        )
        .unwrap();

        let ini = Ini::from_default(&config.join("DefaultEngine.ini"), game.path()).unwrap();
        assert_eq!(ini.values("Core.System", "Paths"), ["..\\..\\Engine\\Content", "extra"]);
        assert_eq!(ini.values("Core.System", "SavePath"), ["changed"]);
        assert_eq!(ini.values("Drop", "Gone"), Vec::<String>::new());
        assert_eq!(ini.values("Drop", "Twice"), ["1", "1"]);
        assert!(ini.sections().all(|section| section != "Configuration"));
        assert_eq!(ini.entries().filter(|(section, ..)| *section == "IniVersion").count(), 2);
    }
}
