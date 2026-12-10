//! Unreal Engine 3 packages as XCOM 2 cooks them (package version 845).

mod package;
mod scan;
mod world;

pub use package::{Export, Import, Index, Key, Name, Package, Table};
pub use scan::{Reference, references};
pub use world::{Object, World};

/// Why a package could not be read or changed.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Unreadable(pub String);

pub type Result<T> = std::result::Result<T, Unreadable>;

pub(crate) fn unreadable<T>(what: impl Into<String>) -> Result<T> {
    Err(Unreadable(what.into()))
}

/// Reads little-endian values from a slice, failing where the slice ends.
pub(crate) struct Reader<'a> {
    pub data: &'a [u8],
    pub at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        match self.at.checked_add(count).and_then(|end| self.data.get(self.at..end)) {
            Some(taken) => {
                self.at += count;
                Ok(taken)
            }
            None => unreadable("the data ends early"),
        }
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    /// A count or an offset, which can't be negative.
    pub fn size(&mut self) -> Result<usize> {
        usize::try_from(self.i32()?).or_else(|_| unreadable("a negative size"))
    }

    /// Skips a string: a length, then that many bytes, or twice as many when the length is negative.
    pub fn skip_string(&mut self) -> Result<()> {
        let length = self.i32()?;
        let wide = if length < 0 { 2 } else { 1 };
        self.take(length.unsigned_abs() as usize * wide).map(|_| ())
    }
}

pub(crate) fn i32_at(data: &[u8], at: usize) -> Result<i32> {
    Reader { data, at }.i32()
}

pub(crate) fn put_i32(data: &mut [u8], at: usize, value: i32) -> Result<()> {
    match data.get_mut(at..at.saturating_add(4)) {
        Some(place) => {
            place.copy_from_slice(&value.to_le_bytes());
            Ok(())
        }
        None => unreadable("a change lies outside the object"),
    }
}
