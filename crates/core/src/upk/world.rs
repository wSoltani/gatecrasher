//! Resolves types across the packages that reference each other, for the reference reader.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::scan::{PROPERTY_CLASSES, Scan};
use super::{Index, Key, Package, Reader, Result, Table, i32_at, unreadable};

/// An export of one of the world's packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Object {
    pub package: usize,
    pub reference: i32,
}

struct Member {
    name: String,
    package: Package,
    index: Index,
    structs: HashMap<String, i32>,
}

pub struct World {
    members: Vec<Member>,
    struct_members: RefCell<HashMap<Object, Rc<Vec<Object>>>>,
    immutable: RefCell<HashMap<Object, bool>>,
    structs: RefCell<HashMap<String, Object>>,
}

impl World {
    /// `packages` are named as other packages refer to them, like `Engine`.
    pub fn new(packages: Vec<(&str, Package)>) -> Self {
        let members = packages
            .into_iter()
            .map(|(name, package)| {
                let mut structs = HashMap::new();
                for reference in 1..=package.exports.len() as i32 {
                    if package.class_name(reference) == "ScriptStruct" {
                        structs.entry(package.name_of(reference)).or_insert(reference);
                    }
                }
                Member { name: name.to_owned(), index: package.index(), package, structs }
            })
            .collect();
        Self {
            members,
            struct_members: RefCell::default(),
            immutable: RefCell::default(),
            structs: RefCell::default(),
        }
    }

    pub fn package(&self, at: usize) -> &Package {
        &self.members[at].package
    }

    pub fn index_of(&self, package: usize) -> &Index {
        &self.members[package].index
    }

    /// The export a reference stands for, in the package that holds it.
    pub fn follow(&self, package: usize, reference: i32) -> Result<Object> {
        if reference > 0 {
            return Ok(Object { package, reference });
        }
        if reference == 0 {
            return unreadable("a value without a type");
        }
        let from = &self.members[package].package;
        let path = from.path(reference);
        let (top, rest) = path.split_once('.').unwrap_or((&path, ""));
        let found = self.members.iter().enumerate().find(|(_, member)| member.name == top).and_then(
            |(at, member)| {
                let key = Key(Table::Export, from.class_name(reference), rest.to_owned(), 0);
                Some(Object { package: at, reference: member.index.find(&key)? })
            },
        );
        found.map_or_else(|| unreadable(format!("{path} was not found")), Ok)
    }

    fn data(&self, object: Object) -> Result<&[u8]> {
        let package = self.package(object.package);
        Ok(package.data(package.export(object.reference)?))
    }

    /// The objects a property refers to after its fixed part: its enum, class, struct or inner
    /// property.
    pub fn property_objects(&self, property: Object) -> Result<Vec<i32>> {
        let data = self.data(property)?;
        let mut reader = Reader { data, at: 20 };
        let replicated = reader.u64()? & 0x20 != 0;
        reader.at = if replicated { 50 } else { 48 };
        (0..data.len().saturating_sub(reader.at) / 4).map(|_| reader.i32()).collect()
    }

    pub fn property_object(&self, property: Object) -> Result<i32> {
        match self.property_objects(property)?.first() {
            Some(first) => Ok(*first),
            None => unreadable("a property without its type"),
        }
    }

    /// How many values a property holds; more than one for a fixed-size array.
    pub fn array_size(&self, property: Object) -> Result<usize> {
        Ok(i32_at(self.data(property)?, 16)? as usize & 0xFFFF)
    }

    /// Where a struct's own fields start: after the net index, and for all but classes the
    /// empty property list.
    fn fields_at(&self, object: Object) -> usize {
        if self.package(object.package).class_name(object.reference) == "Class" { 4 } else { 12 }
    }

    fn own_members(&self, object: Object) -> Result<Vec<Object>> {
        let package = self.package(object.package);
        let mut out = Vec::new();
        let mut child = i32_at(self.data(object)?, self.fields_at(object) + 12)?;
        for _ in 0..package.exports.len() {
            if child <= 0 {
                break;
            }
            let member = Object { package: object.package, reference: child };
            if PROPERTY_CLASSES.contains(&package.class_name(child).as_str()) {
                out.push(member);
            }
            child = i32_at(self.data(member)?, 12)?;
        }
        Ok(out)
    }

    /// A struct's properties in the order they are stored: its own, then its parents'.
    pub fn members(&self, object: Object) -> Result<Rc<Vec<Object>>> {
        if let Some(known) = self.struct_members.borrow().get(&object) {
            return Ok(Rc::clone(known));
        }
        let (mut out, mut at) = (Vec::new(), Some(object));
        while let Some(current) = at {
            if out.len() > u16::MAX as usize {
                return unreadable("a struct that is its own parent");
            }
            out.extend(self.own_members(current)?);
            let parent = i32_at(self.data(current)?, self.fields_at(current) + 4)?;
            at = if parent == 0 { None } else { Some(self.follow(current.package, parent)?) };
        }
        let out = Rc::new(out);
        self.struct_members.borrow_mut().insert(object, Rc::clone(&out));
        Ok(out)
    }

    /// Whether a struct stores its members without name tags.
    pub fn is_immutable(&self, object: Object) -> Result<bool> {
        if let Some(known) = self.immutable.borrow().get(&object) {
            return Ok(*known);
        }
        let mut scan = Scan::new(self, object);
        scan.structure(false)?;
        let immutable = scan.reader.u32()? & 0xA0 != 0;
        self.immutable.borrow_mut().insert(object, immutable);
        Ok(immutable)
    }

    /// The struct with this name, looked for in `package` first.
    pub fn struct_named(&self, package: usize, name: &str) -> Result<Object> {
        if let Some(known) = self.structs.borrow().get(name) {
            return Ok(*known);
        }
        let others = (0..self.members.len()).filter(|other| *other != package);
        let found = std::iter::once(package)
            .chain(others)
            .find_map(|at| Some(Object { package: at, reference: *self.members[at].structs.get(name)? }));
        let Some(found) = found else { return unreadable(format!("the struct {name} was not found")) };
        self.structs.borrow_mut().insert(name.to_owned(), found);
        Ok(found)
    }

    /// The property that describes the items of the array `name` declared by `owner`.
    pub fn array_inner(&self, owner: Object, name: &str) -> Result<Object> {
        for member in self.members(owner)?.iter() {
            let package = self.package(member.package);
            if package.class_name(member.reference) == "ArrayProperty"
                && package.name_of(member.reference) == name
            {
                return Ok(Object { package: member.package, reference: self.property_object(*member)? });
            }
        }
        unreadable(format!("the array {name} was not found"))
    }
}
