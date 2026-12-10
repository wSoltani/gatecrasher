//! Finds every name and object reference inside an object's data, so the data can move to a
//! package that numbers its names and objects differently.

use super::world::{Object, World};
use super::{Name, Package, Reader, Result, unreadable};

/// Where a reference sits in an object's data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference {
    Name(usize),
    Object(usize),
}

pub(super) const PROPERTY_CLASSES: [&str; 14] = [
    "IntProperty",
    "FloatProperty",
    "BoolProperty",
    "ByteProperty",
    "ObjectProperty",
    "ComponentProperty",
    "ClassProperty",
    "StructProperty",
    "ArrayProperty",
    "InterfaceProperty",
    "DelegateProperty",
    "MapProperty",
    "NameProperty",
    "StrProperty",
];

/// Script and values nest; anything deeper than this is damaged data.
const DEEPEST: usize = 256;

pub(super) struct Scan<'a> {
    world: &'a World,
    /// The package being read, by its place in the world and as itself.
    home: usize,
    package: &'a Package,
    pub reader: Reader<'a>,
    depth: usize,
    found: Vec<Reference>,
}

/// The references in an export of one of the world's packages, in the order they are stored.
pub fn references(world: &World, object: Object) -> Result<Vec<Reference>> {
    let package = world.package(object.package);
    let export = package.export(object.reference)?;
    let mut scan = Scan::new(world, object);
    let class = package.class_name(object.reference);
    match class.as_str() {
        "Function" => scan.function()?,
        "ScriptStruct" => {
            scan.structure(false)?;
            scan.reader.take(4)?;
            scan.tagged(object)?;
        }
        "Class" => scan.class()?,
        "State" => {
            scan.structure(false)?;
            scan.state()?;
        }
        "Enum" => {
            scan.field(false)?;
            scan.names()?;
        }
        "Const" => {
            scan.field(false)?;
            scan.reader.skip_string()?;
        }
        property if PROPERTY_CLASSES.contains(&property) => scan.property(property)?,
        other if other == "Texture2D" || export.is_default_object() => {
            scan.reader.take(4)?;
            scan.tagged(world.follow(object.package, export.class)?)?;
            if other == "Texture2D" {
                // The mip table and the pixels hold no references.
                scan.reader.at = scan.reader.data.len();
            }
        }
        other => return unreadable(format!("an object of class {other}")),
    }
    if scan.reader.at != scan.reader.data.len() {
        return unreadable(format!("{} has data left over", package.path(object.reference)));
    }
    Ok(scan.found)
}

impl<'a> Scan<'a> {
    pub fn new(world: &'a World, object: Object) -> Self {
        let package = world.package(object.package);
        let data = package.export(object.reference).map_or(&[][..], |export| package.data(export));
        Self { world, home: object.package, package, reader: Reader::new(data), depth: 0, found: Vec::new() }
    }

    fn skip(&mut self, count: usize) -> Result<()> {
        self.reader.take(count).map(|_| ())
    }

    fn name(&mut self) -> Result<Name> {
        self.found.push(Reference::Name(self.reader.at));
        let name = Name { index: self.reader.i32()?, number: self.reader.i32()? };
        match usize::try_from(name.index) {
            Ok(index) if index < self.package.names.len() => Ok(name),
            _ => unreadable("a name that is not in the package"),
        }
    }

    fn object(&mut self) -> Result<i32> {
        self.found.push(Reference::Object(self.reader.at));
        let reference = self.reader.i32()?;
        let known = if reference < 0 { self.package.imports.len() } else { self.package.exports.len() };
        if reference.unsigned_abs() as usize > known {
            return unreadable("an object that is not in the package");
        }
        Ok(reference)
    }

    fn objects(&mut self, count: usize) -> Result<()> {
        (0..count).try_for_each(|_| self.object().map(|_| ()))
    }

    /// A count, then that many items. Every item takes at least a byte, which bounds the count.
    fn count(&mut self) -> Result<usize> {
        let count = self.reader.size()?;
        if count > self.reader.data.len() - self.reader.at {
            return unreadable("a list longer than its data");
        }
        Ok(count)
    }

    fn names(&mut self) -> Result<()> {
        for _ in 0..self.count()? {
            self.name()?;
        }
        Ok(())
    }

    fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth == DEEPEST {
            return unreadable("data nested too deep");
        }
        self.depth += 1;
        let out = read(self);
        self.depth -= 1;
        out
    }

    /// The start of every field: its net index, no properties, and the next field of its owner.
    /// A class has no property list.
    fn field(&mut self, is_class: bool) -> Result<()> {
        self.skip(4)?;
        if !is_class {
            let name = self.name()?;
            if !self.package.is_none(name) {
                return unreadable("a field with properties");
            }
        }
        self.object().map(|_| ())
    }

    /// A struct, function, state or class up to the end of its script.
    pub fn structure(&mut self, is_class: bool) -> Result<()> {
        self.field(is_class)?;
        // Parent, script text, first child and C++ text, then the line and position in the source.
        self.objects(4)?;
        self.skip(12)?;
        let script = self.reader.size()?;
        let end = self.reader.at.saturating_add(script);
        while self.reader.at < end {
            self.token()?;
        }
        if self.reader.at != end {
            return unreadable("script that runs past its end");
        }
        Ok(())
    }

    fn function(&mut self) -> Result<()> {
        self.structure(false)?;
        // Native index and operator precedence.
        self.skip(3)?;
        let flags = self.reader.u32()?;
        if flags & 0x40 != 0 {
            // A replicated function stores its offset in the replication table.
            self.skip(2)?;
        }
        self.name().map(|_| ())
    }

    /// Probe mask, label table offset and state flags, then the function map.
    fn state(&mut self) -> Result<()> {
        self.skip(10)?;
        for _ in 0..self.count()? {
            self.name()?;
            self.object()?;
        }
        Ok(())
    }

    fn class(&mut self) -> Result<()> {
        self.structure(true)?;
        self.state()?;
        // Class flags, the class it sits within, the config file name.
        self.skip(4)?;
        self.object()?;
        self.name()?;
        for _ in 0..self.count()? {
            self.name()?;
            self.object()?;
        }
        for _ in 0..self.count()? {
            self.objects(2)?;
        }
        // Categories: don't sort, hide, auto expand, auto collapse.
        for _ in 0..4 {
            self.names()?;
        }
        self.skip(4)?;
        self.names()?;
        self.reader.skip_string()?;
        self.name()?;
        self.object().map(|_| ())
    }

    fn property(&mut self, class: &str) -> Result<()> {
        self.field(false)?;
        self.skip(4)?;
        let flags = self.reader.u64()?;
        self.name()?;
        self.name()?;
        self.object()?;
        if flags & 0x20 != 0 {
            // A replicated property stores its offset in the replication table.
            self.skip(2)?;
        }
        self.objects(match class {
            "ByteProperty" | "ObjectProperty" | "ComponentProperty" | "StructProperty" | "ArrayProperty"
            | "InterfaceProperty" => 1,
            "ClassProperty" | "DelegateProperty" | "MapProperty" => 2,
            _ => 0,
        })
    }

    fn tokens(&mut self, count: usize) -> Result<()> {
        (0..count).try_for_each(|_| self.token().map(|_| ()))
    }

    /// Function call arguments, up to the end marker.
    fn arguments(&mut self) -> Result<()> {
        while self.token()? != 0x16 {}
        Ok(())
    }

    fn token(&mut self) -> Result<u8> {
        self.nested(Self::token_inside)
    }

    /// One script token with everything it carries. The byte counts are the engine's own.
    fn token_inside(&mut self) -> Result<u8> {
        let token = self.reader.u8()?;
        match token {
            0x00..=0x03 | 0x48 | 0x29 | 0x20 | 0x3A | 0x0E => self.objects(1)?,
            0x04 | 0x0D | 0x2D | 0x36 | 0x51 => self.tokens(1)?,
            0x05 => {
                self.object()?;
                self.skip(1)?;
                self.tokens(1)?;
            }
            0x06 | 0x5A => self.skip(2)?,
            0x07 | 0x18 => {
                self.skip(2)?;
                self.tokens(1)?;
            }
            0x08 | 0x0B | 0x15..=0x17 | 0x25..=0x28 | 0x2A | 0x30 | 0x31 | 0x3F | 0x4A | 0x53 => {}
            0x09 => {
                self.skip(3)?;
                self.tokens(1)?;
            }
            0x0A => {
                if self.reader.u16()? != 0xFFFF {
                    self.tokens(1)?;
                }
            }
            0x0C => loop {
                let name = self.name()?;
                self.skip(4)?;
                if self.package.is_none(name) {
                    break;
                }
            },
            0x0F | 0x14 | 0x44 | 0x10 | 0x1A => self.tokens(2)?,
            0x11 => self.tokens(5)?,
            0x12 | 0x19 => {
                self.tokens(1)?;
                self.skip(2)?;
                self.object()?;
                self.skip(1)?;
                self.tokens(1)?;
            }
            0x13 | 0x2E | 0x52 => {
                self.object()?;
                self.tokens(1)?;
            }
            0x1B | 0x37 => {
                self.name()?;
                self.arguments()?;
            }
            0x1C => {
                self.object()?;
                self.arguments()?;
            }
            0x1D | 0x1E => self.skip(4)?,
            0x1F => while self.reader.u8()? != 0 {},
            0x34 => while self.reader.u16()? != 0 {},
            0x21 | 0x4B => self.name().map(|_| ())?,
            0x22 | 0x23 => self.skip(12)?,
            0x24 | 0x2C => self.skip(1)?,
            0x2F => {
                self.tokens(1)?;
                self.skip(2)?;
            }
            0x32 | 0x33 => {
                self.object()?;
                self.tokens(2)?;
            }
            0x35 => {
                self.objects(2)?;
                self.skip(2)?;
                self.tokens(1)?;
            }
            0x38 => {
                self.skip(1)?;
                self.tokens(1)?;
            }
            0x39 | 0x40 => self.tokens(4)?,
            0x3B..=0x3E => self.arguments()?,
            0x41 => self.skip(13)?,
            0x42 => {
                self.skip(1)?;
                self.object()?;
                self.name()?;
                self.arguments()?;
            }
            0x43 => {
                self.name()?;
                self.object()?;
            }
            0x45 => {
                self.tokens(1)?;
                self.skip(2)?;
                self.tokens(1)?;
                self.skip(2)?;
                self.tokens(1)?;
            }
            0x46 | 0x55 | 0x56 | 0x59 => {
                self.tokens(1)?;
                self.skip(2)?;
                self.tokens(2)?;
            }
            0x47 | 0x57 => {
                self.tokens(1)?;
                self.skip(2)?;
                self.tokens(3)?;
            }
            0x49 => {
                self.skip(2)?;
                self.tokens(2)?;
            }
            0x54 => self.tokens(3)?,
            0x58 => {
                self.tokens(2)?;
                self.skip(1)?;
                self.tokens(1)?;
                self.skip(2)?;
            }
            0x60..=0x6F => {
                self.skip(1)?;
                self.arguments()?;
            }
            0x70.. => self.arguments()?,
            _ => return unreadable(format!("script token {token:#x}")),
        }
        Ok(token)
    }

    /// Properties stored with a name tag each, up to the name None. `owner` is the struct or
    /// class that declares them.
    pub fn tagged(&mut self, owner: Object) -> Result<()> {
        self.nested(|scan| {
            loop {
                let name = scan.name()?;
                if scan.package.is_none(name) {
                    return Ok(());
                }
                let kind = scan.name()?;
                let size = scan.reader.size()?;
                scan.skip(4)?;
                let package = scan.package;
                let kind = package.names[kind.index as usize].as_str();
                let struct_name = if kind == "StructProperty" { Some(scan.name()?) } else { None };
                match kind {
                    "BoolProperty" => scan.skip(1)?,
                    "ByteProperty" => scan.name().map(|_| ())?,
                    _ => {}
                }
                let end = scan.reader.at.saturating_add(size);
                scan.value(kind, owner, name, struct_name, size)?;
                if scan.reader.at != end {
                    return unreadable(format!("a {kind} of another size than its tag says"));
                }
            }
        })
    }

    fn value(
        &mut self,
        kind: &str,
        owner: Object,
        name: Name,
        struct_name: Option<Name>,
        size: usize,
    ) -> Result<()> {
        match kind {
            "IntProperty" | "FloatProperty" => self.skip(4),
            "BoolProperty" => Ok(()),
            // An enum value is stored as its name, a plain byte as itself.
            "ByteProperty" if size == 8 => self.name().map(|_| ()),
            "ByteProperty" => self.skip(size),
            "ObjectProperty" | "ClassProperty" | "ComponentProperty" | "InterfaceProperty" => self.objects(1),
            "NameProperty" => self.name().map(|_| ()),
            "StrProperty" => self.reader.skip_string(),
            "DelegateProperty" => {
                self.object()?;
                self.name()?;
                self.skip(size.saturating_sub(12))
            }
            "StructProperty" => {
                let Some(struct_name) = struct_name else { return unreadable("a struct without a name") };
                let target = self.world.struct_named(self.home, &self.package.text(struct_name))?;
                self.struct_value(target)
            }
            "ArrayProperty" => {
                let inner = self.world.array_inner(owner, &self.package.text(name))?;
                for _ in 0..self.count()? {
                    self.item(inner)?;
                }
                Ok(())
            }
            other => unreadable(format!("a property of type {other}")),
        }
    }

    /// One value stored without a tag, described by the property that declares it.
    fn item(&mut self, property: Object) -> Result<()> {
        let package = self.world.package(property.package);
        match package.class_name(property.reference).as_str() {
            "IntProperty" | "FloatProperty" => self.skip(4),
            "BoolProperty" => self.skip(1),
            "ByteProperty" if self.world.property_objects(property)?.first() != Some(&0) => {
                self.name().map(|_| ())
            }
            "ByteProperty" => self.skip(1),
            "ObjectProperty" | "ClassProperty" | "ComponentProperty" | "InterfaceProperty" => self.objects(1),
            "NameProperty" => self.name().map(|_| ()),
            "StrProperty" => self.reader.skip_string(),
            "DelegateProperty" => {
                self.object()?;
                self.name().map(|_| ())
            }
            "StructProperty" => {
                let target = self.world.follow(property.package, self.world.property_object(property)?)?;
                self.struct_value(target)
            }
            "ArrayProperty" => {
                let inner =
                    Object { package: property.package, reference: self.world.property_object(property)? };
                for _ in 0..self.count()? {
                    self.item(inner)?;
                }
                Ok(())
            }
            other => unreadable(format!("a value of type {other}")),
        }
    }

    /// An immutable struct stores its members one after another without tags.
    fn struct_value(&mut self, target: Object) -> Result<()> {
        if !self.world.is_immutable(target)? {
            return self.tagged(target);
        }
        self.nested(|scan| {
            for member in scan.world.members(target)?.iter() {
                for _ in 0..scan.world.array_size(*member)? {
                    scan.item(*member)?;
                }
            }
            Ok(())
        })
    }
}
