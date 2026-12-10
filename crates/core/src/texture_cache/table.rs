//! Where the game keeps each texture mip that lives in a texture cache file. The game ships the
//! list as cooker data, one entry per texture and mip level.

use std::collections::HashMap;

use crate::upk::{Name, Package, Reader, Result, unreadable};

const CLASS: &str = "PersistentCookerData";
const LEVEL: &str = ".MipLevel_";

/// How a mip is stored in a texture cache file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub flags: u32,
    pub elements: i32,
    pub size: i32,
    pub offset: i32,
    /// The cache file's name without its extension, in lower case.
    pub cache: String,
}

#[derive(Debug, Default)]
pub struct Table {
    places: HashMap<String, Place>,
}

fn key(texture: &str, level: usize) -> String {
    format!("{texture}{LEVEL}{level}").to_lowercase()
}

impl Table {
    /// Reads the list out of the game's cooker data package.
    pub fn read(cooker_data: &Package) -> Result<Self> {
        let Some(export) = (1..=cooker_data.exports.len() as i32)
            .find(|reference| cooker_data.class_name(*reference) == CLASS)
            .and_then(|reference| cooker_data.export(reference).ok())
        else {
            return unreadable("no cooker data in the package");
        };
        let mut reader = Reader::new(cooker_data.data(export));
        let name = |reader: &mut Reader| -> Result<Name> {
            let name = Name { index: reader.i32()?, number: reader.i32()? };
            match usize::try_from(name.index) {
                Ok(index) if index < cooker_data.names.len() => Ok(name),
                _ => unreadable("a name that is not in the package"),
            }
        };
        reader.i32()?;
        if !cooker_data.is_none(name(&mut reader)?) {
            return unreadable("cooker data with properties");
        }

        // Two lists come first: the classes of every package, then the same per language.
        let skip_objects = |reader: &mut Reader| -> Result<()> {
            for _ in 0..reader.size()? {
                reader.skip_string()?;
                reader.skip_string()?;
            }
            Ok(())
        };
        let skip_packages = |reader: &mut Reader| -> Result<()> {
            for _ in 0..reader.size()? {
                reader.skip_string()?;
                skip_objects(reader)?;
            }
            Ok(())
        };
        skip_packages(&mut reader)?;
        for _ in 0..reader.size()? {
            reader.skip_string()?;
            skip_packages(&mut reader)?;
        }
        if reader.u64()? != 0 {
            return unreadable("cooker data of another kind");
        }

        let mut places = HashMap::new();
        for _ in 0..reader.size()? {
            let key = reader.string()?;
            if !key.contains(LEVEL) {
                return unreadable("cooker data of another kind");
            }
            let (flags, elements, offset, size) =
                (reader.u32()?, reader.i32()?, reader.i32()?, reader.i32()?);
            let cache = cooker_data.text(name(&mut reader)?).to_lowercase();
            places.insert(key.to_lowercase(), Place { flags, elements, size, offset, cache });
        }
        Ok(Self { places })
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// Where the game keeps one mip level of a texture, by the texture's full path.
    pub fn place(&self, texture: &str, level: usize) -> Option<&Place> {
        self.places.get(&key(texture, level))
    }

    #[cfg(test)]
    pub fn of(places: impl IntoIterator<Item = (&'static str, usize, Place)>) -> Self {
        Self {
            places: places.into_iter().map(|(texture, level, place)| (key(texture, level), place)).collect(),
        }
    }
}
