//! Reads where a cooked package says its textures' mips are, and compares that with the game.

use super::table::Table;
use crate::upk::{Export, Name, Package, Reader, Result, unreadable};

/// Classes that store their mips the way `Texture2D` does.
const TEXTURES: [&str; 3] = ["Texture2D", "LightMapTexture2D", "ShadowMapTexture2D"];
const CACHE_NAME: &str = "TextureFileCacheName";
/// Bulk data flags: the data is in another file, or there is none.
const ELSEWHERE: u32 = 0x01;
const UNUSED: u32 = 0x20;
/// Object flag of a class's default object, which has the class's properties and no mips.
const CLASS_DEFAULT: u64 = 0x200;

/// A mip whose place differs from the game's: where its size and offset are in the package's
/// image, and what the game says they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Misplaced {
    pub at: usize,
    pub size: i32,
    pub offset: i32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Compared {
    /// Mips that are where the game keeps them.
    pub right: usize,
    pub misplaced: Vec<Misplaced>,
    /// Textures whose data is laid out in a way this reader doesn't know.
    pub unread: usize,
}

struct Mip {
    /// Where the mip's size is in the texture's data; its offset follows.
    at: usize,
    flags: u32,
    elements: i32,
    size: i32,
    offset: i32,
}

/// Bulk data starts with its flags, element count, size as stored and offset. The data follows
/// unless it is elsewhere.
fn bulk(reader: &mut Reader) -> Result<Mip> {
    let (flags, elements, at) = (reader.u32()?, reader.i32()?, reader.at);
    let (size, offset) = (reader.i32()?, reader.i32()?);
    if flags & (ELSEWHERE | UNUSED) == 0 {
        reader.take(usize::try_from(size).or_else(|_| unreadable("a negative size"))?)?;
    }
    Ok(Mip { at, flags, elements, size, offset })
}

/// The texture cache file a texture names and its mips, largest first.
fn mips(package: &Package, export: &Export) -> Result<(Option<String>, Vec<Mip>)> {
    let mut reader = Reader::new(package.data(export));
    let name = |reader: &mut Reader| -> Result<Name> {
        let name = Name { index: reader.i32()?, number: reader.i32()? };
        match usize::try_from(name.index) {
            Ok(index) if index < package.names.len() => Ok(name),
            _ => unreadable("a name that is not in the package"),
        }
    };
    reader.i32()?;
    let mut cache = None;
    loop {
        let property = name(&mut reader)?;
        if package.is_none(property) {
            break;
        }
        let kind = package.text(name(&mut reader)?);
        let size = reader.size()?;
        reader.i32()?;
        match kind.as_str() {
            "StructProperty" | "ByteProperty" => drop(reader.take(8 + size)?),
            "BoolProperty" => drop(reader.u8()?),
            "NameProperty" if package.text(property) == CACHE_NAME => {
                cache = Some(package.text(name(&mut reader)?));
            }
            _ => drop(reader.take(size)?),
        }
    }
    bulk(&mut reader)?;
    let count = reader.size()?;
    let mut mips = Vec::new();
    for _ in 0..count {
        mips.push(bulk(&mut reader)?);
        reader.take(8)?;
    }
    Ok((cache, mips))
}

/// Compares every mip a package keeps in one of the game's texture cache files with where the
/// game keeps it. A texture is the game's when the game lists it under the same path with the
/// same cache file, storage and element count; anything else is the mod's own and is left out.
/// `own_name` is the package's file name without extension: the game lists the textures a
/// package holds itself under that name.
pub fn compare(package: &Package, own_name: &str, table: &Table) -> Compared {
    let mut compared = Compared::default();
    for reference in 1..=package.exports.len() as i32 {
        if !TEXTURES.contains(&package.class_name(reference).as_str()) {
            continue;
        }
        let Ok(export) = package.export(reference) else { continue };
        if export.flags & CLASS_DEFAULT != 0 {
            continue;
        }
        let (cache, mips) = match mips(package, export) {
            Ok((Some(cache), mips)) => (cache, mips),
            Ok((None, _)) => continue,
            Err(_) => {
                compared.unread += 1;
                continue;
            }
        };
        let (cache, path) = (cache.to_lowercase(), package.path(reference));
        let start = package.place(export).start;
        for (level, mip) in mips.iter().enumerate().filter(|(_, mip)| mip.flags & ELSEWHERE != 0) {
            let listed = table
                .place(&path, level)
                .or_else(|| table.place(&format!("{own_name}.{path}"), level))
                .filter(|place| {
                    place.cache == cache && place.flags == mip.flags && place.elements == mip.elements
                });
            match listed {
                Some(place) if place.size == mip.size && place.offset == mip.offset => compared.right += 1,
                Some(place) => compared.misplaced.push(Misplaced {
                    at: start + mip.at,
                    size: place.size,
                    offset: place.offset,
                }),
                None => {}
            }
        }
    }
    compared
}
