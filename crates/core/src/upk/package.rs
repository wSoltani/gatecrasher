use std::collections::HashMap;
use std::ops::Range;

use serde::Deserialize;

use super::{Reader, Result, unreadable};

const TAG: u32 = 0x9E2A_83C1;
/// Package version 845 with licensee version 120, as one number.
const VERSION: u32 = 845 | 120 << 16;
/// No package of the game comes near this, so a larger size means a damaged file.
const LARGEST: usize = 1 << 30;

/// A name in a package's name table, with the number that tells same-named objects apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name {
    pub index: i32,
    pub number: i32,
}

#[derive(Debug, Clone)]
pub struct Import {
    pub package: Name,
    pub class: Name,
    pub outer: i32,
    pub name: Name,
}

#[derive(Debug, Clone, Default)]
pub struct Export {
    pub class: i32,
    pub parent: i32,
    pub outer: i32,
    pub name: i32,
    pub number: i32,
    pub archetype: i32,
    pub flags: u64,
    pub export_flags: u32,
    pub net_objects: Vec<i32>,
    pub guid: [u8; 16],
    pub package_flags: u32,
    /// Where the object's data sits in the file that was read.
    place: Range<usize>,
    /// Data that takes the place of what the file held.
    data: Option<Vec<u8>>,
}

impl Export {
    /// An empty table entry for the same place in the file.
    pub fn cleared(&self) -> Self {
        Self { place: self.place.clone(), ..Self::default() }
    }

    /// Whether this is a class's default object.
    pub fn is_default_object(&self) -> bool {
        self.flags & 0x200 != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Table {
    #[serde(rename = "E")]
    Export,
    #[serde(rename = "I")]
    Import,
}

/// What an object is, in a form that holds across builds of a package: its table, class, full
/// path and its place among objects that share all three.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct Key(pub Table, pub String, pub String, pub u32);

/// Every object of a package by key. References are positive for exports, negative for imports.
pub struct Index {
    by_key: HashMap<Key, i32>,
    exports: Vec<Key>,
    imports: Vec<Key>,
}

impl Index {
    pub fn find(&self, key: &Key) -> Option<i32> {
        self.by_key.get(key).copied()
    }

    pub fn key(&self, reference: i32) -> Option<&Key> {
        let at = reference.unsigned_abs() as usize;
        if reference > 0 { self.exports.get(at - 1) } else { self.imports.get(at.checked_sub(1)?) }
    }
}

pub struct Package {
    bytes: Vec<u8>,
    /// Where the summary's counts and offsets start, after the folder name.
    fields: usize,
    name_offset: usize,
    depends: Range<usize>,
    generations: usize,
    read_exports: usize,
    pub names: Vec<String>,
    pub name_flags: Vec<u64>,
    pub imports: Vec<Import>,
    pub exports: Vec<Export>,
}

impl Package {
    /// Reads a package file, unpacking it first when the whole file is compressed.
    pub fn read(file: Vec<u8>) -> Result<Self> {
        let bytes = unpack(file)?;
        let mut reader = Reader::new(&bytes);
        if reader.u32()? != TAG || reader.u32()? != VERSION {
            return unreadable("not a package of this game");
        }
        let header_size = reader.size()?;
        reader.skip_string()?;
        let fields = reader.at;
        reader.u32()?;
        let (name_count, name_offset) = (reader.size()?, reader.size()?);
        let (export_count, export_offset) = (reader.size()?, reader.size()?);
        let (import_count, import_offset) = (reader.size()?, reader.size()?);
        let depends_offset = reader.size()?;
        reader.take(32)?;
        let generations = reader.size()?;
        reader.take(generations.saturating_mul(12))?;
        if generations == 0 || reader.at > name_offset {
            return unreadable("an unusual summary");
        }

        reader.at = name_offset;
        let (mut names, mut name_flags) = (Vec::new(), Vec::new());
        for _ in 0..name_count {
            let start = reader.at;
            let name = string(&mut reader)?;
            if string_bytes(&name) != bytes[start..reader.at] {
                return unreadable("an unusual name");
            }
            names.push(name);
            name_flags.push(reader.u64()?);
        }
        if reader.at != import_offset {
            return unreadable("the imports are not where they should be");
        }
        let name = |reader: &mut Reader| -> Result<Name> {
            let name = Name { index: reader.i32()?, number: reader.i32()? };
            match usize::try_from(name.index) {
                Ok(index) if index < name_count => Ok(name),
                _ => unreadable("a name that is not in the package"),
            }
        };
        let object = |reader: &mut Reader| -> Result<i32> {
            let reference = reader.i32()?;
            let known = if reference < 0 { import_count } else { export_count };
            if reference.unsigned_abs() as usize > known {
                return unreadable("an object that is not in the package");
            }
            Ok(reference)
        };
        let mut imports = Vec::new();
        for _ in 0..import_count {
            imports.push(Import {
                package: name(&mut reader)?,
                class: name(&mut reader)?,
                outer: object(&mut reader)?,
                name: name(&mut reader)?,
            });
        }
        if reader.at != export_offset {
            return unreadable("the exports are not where they should be");
        }
        let mut exports = Vec::new();
        for _ in 0..export_count {
            let (class, parent, outer) = (object(&mut reader)?, object(&mut reader)?, object(&mut reader)?);
            let Name { index, number } = name(&mut reader)?;
            let (archetype, flags) = (object(&mut reader)?, reader.u64()?);
            let (size, offset, export_flags) = (reader.size()?, reader.size()?, reader.u32()?);
            let net_count = reader.size()?;
            let net_objects = (0..net_count).map(|_| reader.i32()).collect::<Result<_>>()?;
            let mut guid = [0; 16];
            guid.copy_from_slice(reader.take(16)?);
            let place = offset..offset.saturating_add(size);
            if place.end > bytes.len() {
                return unreadable("an object lies outside the file");
            }
            exports.push(Export {
                class,
                parent,
                outer,
                name: index,
                number,
                archetype,
                flags,
                export_flags,
                net_objects,
                guid,
                package_flags: reader.u32()?,
                place,
                data: None,
            });
        }
        if reader.at != depends_offset || header_size < depends_offset || header_size > bytes.len() {
            return unreadable("the export table is not where it should be");
        }
        Ok(Self {
            fields,
            name_offset,
            depends: depends_offset..header_size,
            generations,
            read_exports: exports.len(),
            names,
            name_flags,
            imports,
            exports,
            bytes,
        })
    }

    /// An object's name, with the suffix that tells same-named objects apart.
    pub fn text(&self, name: Name) -> String {
        let text = &self.names[name.index as usize];
        if name.number == 0 { text.clone() } else { format!("{text}_{}", name.number - 1) }
    }

    pub fn is_none(&self, name: Name) -> bool {
        name.number == 0 && self.names[name.index as usize] == "None"
    }

    fn object_name(&self, reference: i32) -> Name {
        if reference > 0 {
            let export = &self.exports[reference as usize - 1];
            Name { index: export.name, number: export.number }
        } else {
            self.imports[reference.unsigned_abs() as usize - 1].name
        }
    }

    fn outer(&self, reference: i32) -> i32 {
        if reference > 0 {
            self.exports[reference as usize - 1].outer
        } else {
            self.imports[reference.unsigned_abs() as usize - 1].outer
        }
    }

    pub fn name_of(&self, reference: i32) -> String {
        self.text(self.object_name(reference))
    }

    /// The names from the outermost object down to this one, joined with dots.
    pub fn path(&self, mut reference: i32) -> String {
        let mut parts = Vec::new();
        while reference != 0 && parts.len() < 64 {
            parts.push(self.name_of(reference));
            reference = self.outer(reference);
        }
        parts.reverse();
        parts.join(".")
    }

    pub fn class_name(&self, reference: i32) -> String {
        if reference > 0 {
            match self.exports[reference as usize - 1].class {
                0 => "Class".to_owned(),
                class => self.name_of(class),
            }
        } else {
            self.text(self.imports[reference.unsigned_abs() as usize - 1].class)
        }
    }

    pub fn export(&self, reference: i32) -> Result<&Export> {
        match usize::try_from(reference).ok().and_then(|at| self.exports.get(at.checked_sub(1)?)) {
            Some(export) => Ok(export),
            None => unreadable("an object that is not in the package"),
        }
    }

    pub fn data<'a>(&'a self, export: &'a Export) -> &'a [u8] {
        export.data.as_deref().unwrap_or(&self.bytes[export.place.clone()])
    }

    pub fn set_data(&mut self, reference: i32, data: Vec<u8>) -> Result<()> {
        match usize::try_from(reference).ok().and_then(|at| self.exports.get_mut(at.checked_sub(1)?)) {
            Some(export) => {
                export.data = Some(data);
                Ok(())
            }
            None => unreadable("an object that is not in the package"),
        }
    }

    pub fn index(&self) -> Index {
        let mut by_key = HashMap::new();
        let mut seen: HashMap<(Table, String, String), u32> = HashMap::new();
        let mut keys = |table: Table, count: usize, sign: i32| -> Vec<Key> {
            (1..=count as i32)
                .map(|at| {
                    let reference = sign * at;
                    let base = (table, self.class_name(reference), self.path(reference));
                    let ordinal = seen.entry(base.clone()).or_insert(0);
                    let key = Key(base.0, base.1, base.2, *ordinal);
                    *ordinal += 1;
                    by_key.insert(key.clone(), reference);
                    key
                })
                .collect()
        };
        let exports = keys(Table::Export, self.exports.len(), 1);
        let imports = keys(Table::Import, self.imports.len(), -1);
        Index { by_key, exports, imports }
    }

    /// Where each name is in the name table; the first one stands when a name is there twice.
    pub fn name_index(&self) -> HashMap<String, i32> {
        let mut index = HashMap::new();
        for (at, name) in self.names.iter().enumerate().rev() {
            index.insert(name.clone(), at as i32);
        }
        index
    }

    /// The package as a file, never compressed. Objects are laid out one after another in table
    /// order; an empty one keeps the offset it had.
    pub fn write(&self) -> Vec<u8> {
        let mut names = Vec::new();
        for (name, flags) in self.names.iter().zip(&self.name_flags) {
            names.extend(string_bytes(name));
            names.extend(flags.to_le_bytes());
        }
        let imports_size = self.imports.len() * 28;
        let exports_size: usize = self.exports.iter().map(|export| 68 + 4 * export.net_objects.len()).sum();
        let added = self.exports.len() - self.read_exports;
        let import_offset = self.name_offset + names.len();
        let export_offset = import_offset + imports_size;
        let depends_offset = export_offset + exports_size;
        let header_size = depends_offset + self.depends.len() + 4 * added;

        let mut out = self.bytes[..self.name_offset].to_vec();
        let mut put =
            |at: usize, value: usize| out[at..at + 4].copy_from_slice(&(value as i32).to_le_bytes());
        put(8, header_size);
        put(self.fields + 4, self.names.len());
        put(self.fields + 12, self.exports.len());
        put(self.fields + 16, export_offset);
        put(self.fields + 20, self.imports.len());
        put(self.fields + 24, import_offset);
        put(self.fields + 28, depends_offset);
        put(self.fields + 32, header_size);
        let generation = self.fields + 68 + 12 * (self.generations - 1);
        put(generation, self.exports.len());
        put(generation + 4, self.names.len());

        out.extend(names);
        let int = |out: &mut Vec<u8>, value: i32| out.extend(value.to_le_bytes());
        for import in &self.imports {
            for value in [
                import.package.index,
                import.package.number,
                import.class.index,
                import.class.number,
                import.outer,
                import.name.index,
                import.name.number,
            ] {
                int(&mut out, value);
            }
        }
        let mut at = header_size;
        for export in &self.exports {
            let size = self.data(export).len();
            let offset = if size == 0 { export.place.start } else { at };
            at += size;
            for value in
                [export.class, export.parent, export.outer, export.name, export.number, export.archetype]
            {
                int(&mut out, value);
            }
            out.extend(export.flags.to_le_bytes());
            int(&mut out, size as i32);
            int(&mut out, offset as i32);
            out.extend(export.export_flags.to_le_bytes());
            int(&mut out, export.net_objects.len() as i32);
            for value in &export.net_objects {
                int(&mut out, *value);
            }
            out.extend(export.guid);
            out.extend(export.package_flags.to_le_bytes());
        }
        out.extend(&self.bytes[self.depends.clone()]);
        out.resize(out.len() + 4 * added, 0);
        out.reserve(at - header_size);
        for export in &self.exports {
            out.extend(self.data(export));
        }
        out
    }
}

fn string(reader: &mut Reader) -> Result<String> {
    let length = reader.i32()?;
    let text: String = if length < 0 {
        let units = reader.take(length.unsigned_abs() as usize * 2)?;
        let units: Vec<u16> =
            units.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        reader.take(length as usize)?.iter().map(|byte| char::from(*byte)).collect()
    };
    Ok(text.trim_end_matches('\0').to_owned())
}

/// A string as packages store it: one byte per character where every character fits in one.
fn string_bytes(text: &str) -> Vec<u8> {
    if text.is_empty() {
        return 0i32.to_le_bytes().to_vec();
    }
    let narrow: Option<Vec<u8>> = text.chars().map(|character| u8::try_from(character).ok()).collect();
    match narrow {
        Some(mut narrow) => {
            narrow.push(0);
            let mut out = (narrow.len() as i32).to_le_bytes().to_vec();
            out.extend(narrow);
            out
        }
        None => {
            let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let mut out = (-(units.len() as i32)).to_le_bytes().to_vec();
            out.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
            out
        }
    }
}

/// A file compressed as a whole starts with the tag, a block size, the packed and the unpacked
/// size, then both sizes of every block, then the blocks. A plain package has its version
/// where the block size would be.
fn unpack(file: Vec<u8>) -> Result<Vec<u8>> {
    let mut reader = Reader::new(&file);
    if reader.u32()? != TAG {
        return unreadable("not a package");
    }
    let block_size = reader.u32()? as usize;
    if block_size as u32 == VERSION {
        return Ok(file);
    }
    reader.u32()?;
    let size = reader.u32()? as usize;
    if block_size == 0 || size > LARGEST {
        return unreadable("not a package of this game");
    }
    let blocks: Vec<(usize, usize)> = (0..size.div_ceil(block_size))
        .map(|_| Ok((reader.u32()? as usize, reader.u32()? as usize)))
        .collect::<Result<_>>()?;
    let mut out = vec![0; size];
    let mut at = 0usize;
    for (packed, unpacked) in blocks {
        let (source, target) = (reader.take(packed)?, out.get_mut(at..at.saturating_add(unpacked)));
        let Some(target) = target else { return unreadable("the blocks don't add up") };
        match oozextract::Extractor::new().read_from_slice(source, target) {
            Ok(written) if written == unpacked => at += unpacked,
            _ => return unreadable("a compressed block is damaged"),
        }
    }
    if at != size {
        return unreadable("the blocks don't add up");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(out: &mut Vec<u8>, value: i32) {
        out.extend(value.to_le_bytes());
    }

    /// A small package laid out like the game's: the class `Thing` imported from `Core`, and
    /// two objects of it, `Outer` and `Outer.Inner_1`.
    fn small() -> Vec<u8> {
        let names = ["None", "Core", "Class", "Thing", "Outer", "Inner"];
        let mut table = Vec::new();
        for name in names {
            table.extend(string_bytes(name));
            table.extend(7u64.to_le_bytes());
        }
        let data: [&[u8]; 2] = [&[1, 2, 3, 4, 5], &[9, 9]];
        let name_offset = 12 + 9 + 68 + 12 + 20;
        let export_offset = name_offset + table.len() + 28;
        let depends_offset = export_offset + 2 * 68;
        let header_size = depends_offset + 8;

        let mut out = Vec::new();
        out.extend(TAG.to_le_bytes());
        out.extend(VERSION.to_le_bytes());
        int(&mut out, header_size as i32);
        out.extend(string_bytes("None"));
        out.extend(1u32.to_le_bytes());
        for value in
            [names.len(), name_offset, 2, export_offset, 1, name_offset + table.len(), depends_offset]
        {
            int(&mut out, value as i32);
        }
        for value in [header_size as i32, 0, 0, 0] {
            int(&mut out, value);
        }
        out.extend([7; 16]);
        for value in [1, 2, names.len() as i32, 0] {
            int(&mut out, value);
        }
        out.extend([3; 20]);
        out.extend(table);
        for value in [1, 0, 2, 0, 0, 3, 0] {
            int(&mut out, value);
        }
        let mut offset = header_size;
        for (outer, name, number, data) in [(0, 4, 0, data[0]), (1, 5, 2, data[1])] {
            for value in [-1, 0, outer, name, number, 0] {
                int(&mut out, value);
            }
            out.extend(0x0F00_0000_0000_0004u64.to_le_bytes());
            int(&mut out, data.len() as i32);
            int(&mut out, offset as i32);
            out.extend([0; 28]);
            offset += data.len();
        }
        out.extend([0; 8]);
        out.extend(data.concat());
        out
    }

    #[test]
    fn a_package_reads_and_writes_back_as_it_was() {
        let file = small();
        let package = Package::read(file.clone()).unwrap();
        assert_eq!(package.names.len(), 6);
        assert_eq!(package.path(2), "Outer.Inner_1");
        assert_eq!(package.class_name(2), "Thing");
        assert_eq!(package.path(-1), "Thing");
        assert_eq!(package.data(package.export(2).unwrap()), [9, 9]);
        assert!(package.export(3).is_err() && package.export(0).is_err());
        assert_eq!(package.write(), file);
    }

    #[test]
    fn objects_are_found_by_class_path_and_place() {
        let package = Package::read(small()).unwrap();
        let index = package.index();
        let inner = Key(Table::Export, "Thing".into(), "Outer.Inner_1".into(), 0);
        assert_eq!(index.find(&inner), Some(2));
        assert_eq!(index.key(2), Some(&inner));
        assert_eq!(index.find(&Key(Table::Import, "Class".into(), "Thing".into(), 0)), Some(-1));
        assert_eq!(index.find(&Key(Table::Export, "Thing".into(), "Outer".into(), 1)), None);
        assert!(index.key(0).is_none() && index.key(3).is_none());
    }

    #[test]
    fn added_names_objects_and_data_survive_a_round_trip() {
        let mut package = Package::read(small()).unwrap();
        package.names.push("Añadido".into());
        package.name_flags.push(7);
        package.set_data(1, vec![8; 12]).unwrap();
        let mut added = package.exports[0].cleared();
        (added.class, added.outer, added.name) = (-1, 1, 6);
        package.exports.push(added);
        package.set_data(3, vec![4; 3]).unwrap();

        let again = Package::read(package.write()).unwrap();
        assert_eq!(again.names[6], "Añadido");
        assert_eq!(again.path(3), "Outer.Añadido");
        assert_eq!(again.data(again.export(1).unwrap()), [8; 12]);
        assert_eq!(again.data(again.export(2).unwrap()), [9, 9]);
        assert_eq!(again.data(again.export(3).unwrap()), [4; 3]);
        assert_eq!(again.write(), package.write());
    }

    #[test]
    fn a_damaged_file_is_refused_instead_of_read_wrongly() {
        let file = small();
        assert!(Package::read(file[..file.len() - 1].to_vec()).is_err());
        assert!(Package::read(b"not a package".to_vec()).is_err());
        let mut other_version = file.clone();
        other_version[4] = 0x4E;
        assert!(Package::read(other_version).is_err());
        let mut compressed = file;
        compressed[4..8].copy_from_slice(&0x20000u32.to_le_bytes());
        assert!(Package::read(compressed).is_err());
    }
}
