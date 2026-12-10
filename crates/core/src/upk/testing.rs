//! Builds small packages laid out like the game's, for tests.

pub(crate) use super::package::string_bytes;
use super::package::{STORED_COMPRESSED, TAG, VERSION};

fn int(out: &mut Vec<u8>, value: i32) {
    out.extend(value.to_le_bytes());
}

pub struct Object {
    pub class: i32,
    pub outer: i32,
    pub name: i32,
    pub number: i32,
    pub flags: u64,
    pub data: Vec<u8>,
}

impl Object {
    pub const PLAIN: u64 = 0x0F00_0000_0000_0004;
    pub const CLASS_DEFAULT: u64 = 0x0007_0004_0000_0200;
}

/// A package with one generation and no dependencies.
pub struct Draft {
    pub flags: u32,
    pub names: Vec<&'static str>,
    /// Each import: the package and class names with their numbers, the outer object, the name
    /// with its number.
    pub imports: Vec<[i32; 7]>,
    pub objects: Vec<Object>,
}

impl Draft {
    /// The summary up to the names: 12 bytes, the folder name, 68 bytes of counts and offsets,
    /// one generation, then the versions, no compression, no chunks and the package's source.
    pub const NAME_OFFSET: usize = 12 + 9 + 68 + 12 + 20;

    pub fn build(&self) -> Vec<u8> {
        let mut table = Vec::new();
        for name in &self.names {
            table.extend(string_bytes(name));
            table.extend(7u64.to_le_bytes());
        }
        let import_offset = Self::NAME_OFFSET + table.len();
        let export_offset = import_offset + 28 * self.imports.len();
        let depends_offset = export_offset + 68 * self.objects.len();
        let header_size = depends_offset + 4 * self.objects.len();

        let mut out = Vec::new();
        out.extend(TAG.to_le_bytes());
        out.extend(VERSION.to_le_bytes());
        int(&mut out, header_size as i32);
        out.extend(string_bytes("None"));
        out.extend(self.flags.to_le_bytes());
        for value in [
            self.names.len(),
            Self::NAME_OFFSET,
            self.objects.len(),
            export_offset,
            self.imports.len(),
            import_offset,
            depends_offset,
        ] {
            int(&mut out, value as i32);
        }
        for value in [header_size as i32, 0, 0, 0] {
            int(&mut out, value);
        }
        out.extend([7; 16]);
        for value in [1, self.objects.len() as i32, self.names.len() as i32, 0] {
            int(&mut out, value);
        }
        for value in [8917, 136, 0, 0, 3] {
            int(&mut out, value);
        }
        out.extend(table);
        for import in &self.imports {
            for value in import {
                int(&mut out, *value);
            }
        }
        let mut offset = header_size;
        for object in &self.objects {
            for value in [object.class, 0, object.outer, object.name, object.number, 0] {
                int(&mut out, value);
            }
            out.extend(object.flags.to_le_bytes());
            int(&mut out, object.data.len() as i32);
            int(&mut out, offset as i32);
            out.extend([0; 28]);
            offset += object.data.len();
        }
        out.resize(header_size, 0);
        for object in &self.objects {
            out.extend(&object.data);
        }
        out
    }
}

/// One chunk: its header, the sizes of its blocks, then the blocks, each stored as it is behind
/// the two bytes that tell the unpacker so.
fn chunk(data: &[u8]) -> Vec<u8> {
    const BLOCK: usize = 0x2_0000;
    let blocks: Vec<&[u8]> = data.chunks(BLOCK).collect();
    let mut out = Vec::new();
    out.extend(TAG.to_le_bytes());
    for value in [BLOCK, data.len() + 2 * blocks.len(), data.len()] {
        int(&mut out, value as i32);
    }
    for block in &blocks {
        int(&mut out, block.len() as i32 + 2);
        int(&mut out, block.len() as i32);
    }
    for block in blocks {
        out.extend([0xCC, 0x06]);
        out.extend(block);
    }
    out
}

/// A built package the way the cooker stores a mod's: everything after the summary in chunks
/// of `size` bytes, which the summary lists.
pub fn chunked(plain: &[u8], size: usize) -> Vec<u8> {
    let (summary, rest) = plain.split_at(Draft::NAME_OFFSET);
    let chunks: Vec<Vec<u8>> = rest.chunks(size).map(chunk).collect();
    let table_at = Draft::NAME_OFFSET - 4;
    let mut out = summary[..table_at].to_vec();
    let flags = u32::from_le_bytes(out[21..25].try_into().unwrap()) | STORED_COMPRESSED;
    out[21..25].copy_from_slice(&flags.to_le_bytes());
    out[table_at - 8..table_at - 4].copy_from_slice(&8u32.to_le_bytes());
    out[table_at - 4..].copy_from_slice(&(chunks.len() as u32).to_le_bytes());
    let mut packed_at = Draft::NAME_OFFSET + 16 * chunks.len();
    let mut unpacked_at = Draft::NAME_OFFSET;
    for (packed, unpacked) in chunks.iter().zip(rest.chunks(size)) {
        for value in [unpacked_at, unpacked.len(), packed_at, packed.len()] {
            int(&mut out, value as i32);
        }
        packed_at += packed.len();
        unpacked_at += unpacked.len();
    }
    out.extend(&summary[table_at..]);
    out.extend(chunks.concat());
    out
}
