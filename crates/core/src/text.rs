use std::fs;
use std::io::Write;
use std::path::Path;

use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1252};

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFile {
    pub text: String,
    pub encoding: Encoding,
}

pub fn decode(bytes: &[u8]) -> TextFile {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return TextFile { text: String::from_utf8_lossy(rest).into_owned(), encoding: Encoding::Utf8Bom };
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return TextFile { text: UTF_16LE.decode(bytes).0.into_owned(), encoding: Encoding::Utf16Le };
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return TextFile { text: UTF_16BE.decode(bytes).0.into_owned(), encoding: Encoding::Utf16Be };
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => TextFile { text: text.to_owned(), encoding: Encoding::Utf8 },
        Err(_) => {
            TextFile { text: WINDOWS_1252.decode(bytes).0.into_owned(), encoding: Encoding::Windows1252 }
        }
    }
}

pub fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat(),
        Encoding::Utf16Le => utf16(text, [0xFF, 0xFE], u16::to_le_bytes),
        Encoding::Utf16Be => utf16(text, [0xFE, 0xFF], u16::to_be_bytes),
        Encoding::Windows1252 => WINDOWS_1252.encode(text).0.into_owned(),
    }
}

fn utf16(text: &str, bom: [u8; 2], to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    bom.into_iter().chain(text.encode_utf16().flat_map(to_bytes)).collect()
}

pub fn read(path: &Path) -> Result<TextFile> {
    fs::read(path).map(|bytes| decode(&bytes)).map_err(Error::io("read", path))
}

/// Writes through a temporary file in the same folder, so a crash never leaves a half-written ini.
pub fn write(path: &Path, text: &str, encoding: Encoding) -> Result<()> {
    let folder = path.parent().ok_or_else(|| Error::Invalid(format!("{} has no folder", path.display())))?;
    fs::create_dir_all(folder).map_err(Error::io("create", folder))?;
    let mut staged = tempfile::NamedTempFile::new_in(folder).map_err(Error::io("write", path))?;
    staged.write_all(&encode(text, encoding)).map_err(Error::io("write", path))?;
    staged.persist(path).map_err(|failure| Error::io("write", path)(failure.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_encoding() {
        let sample = "[Section]\r\nKey=Värde\r\n";
        for encoding in
            [Encoding::Utf8, Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Windows1252]
        {
            let decoded = decode(&encode(sample, encoding));
            assert_eq!(decoded.text, sample, "{encoding:?}");
            assert_eq!(decoded.encoding, encoding);
        }
    }

    #[test]
    fn write_replaces_the_file_in_place() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("nested").join("XComModOptions.ini");
        write(&path, "one", Encoding::Utf8).unwrap();
        write(&path, "two", Encoding::Utf16Le).unwrap();
        assert_eq!(read(&path).unwrap(), TextFile { text: "two".into(), encoding: Encoding::Utf16Le });
    }
}
