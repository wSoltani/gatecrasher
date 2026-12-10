//! The Epic patch as a list of edits: which objects of the Highlander's packages take their
//! content from the game's own packages, and how they link to the objects around them.

use std::collections::HashMap;

use serde::Deserialize;

use crate::upk::{
    Export, Import, Index, Key, Name, Object, Package, Reference, Result, Unreadable, World, i32_at, put_i32,
    references, unreadable,
};

#[derive(Deserialize)]
pub struct Recipe {
    #[serde(rename = "Engine")]
    pub engine: Part,
    #[serde(rename = "XComGame")]
    pub game: Part,
}

impl Recipe {
    pub fn built_in() -> Self {
        serde_json::from_str(include_str!("recipe.json")).expect("the built-in recipe is valid")
    }
}

/// The edits for one package.
#[derive(Deserialize)]
pub struct Part {
    /// Names changed in place: old text, new text, flags.
    #[serde(default)]
    renames: Vec<(String, String, u64)>,
    /// Names added when the package lacks them, with their flags.
    names: Vec<(String, u64)>,
    #[serde(default)]
    imports: Vec<ImportEdit>,
    exports: Vec<ExportEdit>,
}

/// An object an edit points at.
#[derive(Deserialize)]
enum Target {
    /// One the package has before the patch.
    #[serde(rename = "k")]
    Known(Key),
    /// One the patch places, by the edit's id.
    #[serde(rename = "i")]
    Placed(String),
}

type Named = (String, i32);

#[derive(Deserialize)]
struct ImportEdit {
    id: String,
    /// The import to overwrite; a new one is added without it.
    slot: Option<Key>,
    /// The object of the game's package this one answers to.
    stands: Option<Key>,
    pkg: Named,
    cls: Named,
    outer: Option<Target>,
    name: Named,
}

#[derive(Deserialize)]
struct ExportEdit {
    id: String,
    /// The export to overwrite; a new one is added without it.
    slot: Option<Key>,
    stands: Option<Key>,
    /// `slot` is also the object of the game's package to answer to and take the data from.
    #[serde(default)]
    same: bool,
    /// A new export table entry.
    entry: Option<Entry>,
    /// The first four bytes of the data; the ones in place stay without it.
    net_index: Option<i32>,
    /// The object of the game's package the data comes from.
    stock: Option<Key>,
    /// The data itself, for filler objects that exist in no game package.
    bytes: Option<String>,
    /// Names and objects the data refers to that differ from what the game's package says.
    #[serde(default)]
    names: Vec<(usize, String)>,
    #[serde(default)]
    objects: Vec<(usize, Option<Target>)>,
    /// Spans kept from the data in place: position and length.
    #[serde(default)]
    keep: Vec<(usize, usize)>,
    /// Bytes set as given.
    #[serde(default)]
    raw: Vec<(usize, String)>,
}

#[derive(Deserialize)]
struct Entry {
    cls: Option<Target>,
    sup: Option<Target>,
    outer: Option<Target>,
    name: Named,
    #[serde(default)]
    flags: u64,
}

fn hex(text: &str) -> Result<Vec<u8>> {
    let digits = text.as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
    match digits.chunks(2).map(byte).collect::<Option<Vec<u8>>>() {
        Some(bytes) if digits.len().is_multiple_of(2) => Ok(bytes),
        _ => unreadable("the recipe holds damaged data"),
    }
}

fn span(data: &mut [u8], at: usize, length: usize) -> Result<&mut [u8]> {
    data.get_mut(at..at.saturating_add(length))
        .ok_or_else(|| Unreadable("a change lies outside the object".into()))
}

/// One package being patched: `target` is the Highlander's, `stock` the game's own.
struct Patch<'a> {
    world: &'a World,
    stock: usize,
    names: HashMap<String, i32>,
    index: Index,
    placed: HashMap<&'a str, i32>,
    stands: HashMap<&'a Key, i32>,
}

impl<'a> Patch<'a> {
    fn name(&self, text: &str) -> Result<i32> {
        self.names.get(text).copied().ok_or_else(|| Unreadable(format!("the name {text} is missing")))
    }

    fn named(&self, (text, number): &Named) -> Result<Name> {
        Ok(Name { index: self.name(text)?, number: *number })
    }

    fn known(&self, key: &Key) -> Result<i32> {
        self.index.find(key).ok_or_else(|| Unreadable(format!("{} {} is missing", key.1, key.2)))
    }

    fn find(&self, target: &Option<Target>) -> Result<i32> {
        match target {
            None => Ok(0),
            Some(Target::Known(key)) => self.known(key),
            Some(Target::Placed(id)) => self
                .placed
                .get(id.as_str())
                .copied()
                .ok_or_else(|| Unreadable("the recipe is damaged".into())),
        }
    }

    /// Where an object of the game's package is in the patched one.
    fn placed_for(&self, reference: i32) -> Result<i32> {
        if reference == 0 {
            return Ok(0);
        }
        let Some(key) = self.world.index_of(self.stock).key(reference) else {
            return unreadable("an object that is not in the game's package");
        };
        self.stands.get(key).copied().map_or_else(|| self.known(key), Ok)
    }

    /// The data of an object of the game's package, with its names and objects renumbered.
    fn stock_data(&self, edit: &ExportEdit, key: &Key, before: Option<&[u8]>) -> Result<Vec<u8>> {
        let stock = self.world.package(self.stock);
        let Some(reference) = self.world.index_of(self.stock).find(key) else {
            return unreadable(format!("the game's {} {} is missing", key.1, key.2));
        };
        let mut data = stock.data(stock.export(reference)?).to_vec();
        let set_later = |at: usize| {
            edit.names.iter().any(|(place, _)| *place == at)
                || edit.objects.iter().any(|(place, _)| *place == at)
        };
        for found in references(self.world, Object { package: self.stock, reference })? {
            match found {
                Reference::Name(at) if !set_later(at) => {
                    let name = self.name(&stock.names[i32_at(&data, at)? as usize])?;
                    put_i32(&mut data, at, name)?;
                }
                Reference::Object(at) if !set_later(at) => {
                    let object = self.placed_for(i32_at(&data, at)?)?;
                    put_i32(&mut data, at, object)?;
                }
                _ => {}
            }
        }
        for (at, length) in &edit.keep {
            let kept = before.and_then(|before| before.get(*at..at.saturating_add(*length)));
            let Some(kept) = kept else { return unreadable("the object to keep data from is too short") };
            span(&mut data, *at, *length)?.copy_from_slice(kept);
        }
        for (at, bytes) in &edit.raw {
            let bytes = hex(bytes)?;
            span(&mut data, *at, bytes.len())?.copy_from_slice(&bytes);
        }
        Ok(data)
    }
}

impl Part {
    /// Applies the edits to `target`. `stock` is the place in `world` of the game's package of
    /// the same name.
    pub fn apply(&self, target: &mut Package, world: &World, stock: usize) -> Result<()> {
        // Edits name objects as the package has them before any name changes.
        let index = target.index();
        let mut names = target.name_index();
        for (old, new, flags) in &self.renames {
            let Some(at) = names.remove(old) else { return unreadable(format!("the name {old} is missing")) };
            target.names[at as usize] = new.clone();
            target.name_flags[at as usize] = *flags;
            names.entry(new.clone()).or_insert(at);
        }
        for (text, flags) in &self.names {
            if !names.contains_key(text) {
                names.insert(text.clone(), target.names.len() as i32);
                target.names.push(text.clone());
                target.name_flags.push(*flags);
            }
        }

        let mut patch = Patch { world, stock, names, index, placed: HashMap::new(), stands: HashMap::new() };
        for edit in &self.imports {
            let at = match &edit.slot {
                Some(slot) => patch.known(slot)?,
                None => {
                    let none = Name { index: 0, number: 0 };
                    target.imports.push(Import { package: none, class: none, outer: 0, name: none });
                    -(target.imports.len() as i32)
                }
            };
            patch.placed.insert(&edit.id, at);
            if let Some(stands) = &edit.stands {
                patch.stands.insert(stands, at);
            }
        }
        for edit in &self.exports {
            let at = match &edit.slot {
                Some(slot) => patch.known(slot)?,
                None => {
                    target.exports.push(Export::default());
                    target.exports.len() as i32
                }
            };
            patch.placed.insert(&edit.id, at);
            if let Some(stands) = edit.stands.as_ref().or(edit.slot.as_ref().filter(|_| edit.same)) {
                patch.stands.insert(stands, at);
            }
        }

        for edit in &self.imports {
            let import = Import {
                package: patch.named(&edit.pkg)?,
                class: patch.named(&edit.cls)?,
                outer: patch.find(&edit.outer)?,
                name: patch.named(&edit.name)?,
            };
            target.imports[patch.placed[edit.id.as_str()].unsigned_abs() as usize - 1] = import;
        }
        for edit in &self.exports {
            let at = patch.placed[edit.id.as_str()];
            let export = &target.exports[at as usize - 1];
            let before = edit.slot.is_some().then(|| target.data(export).to_vec());
            let mut entry = None;
            if let Some(new) = &edit.entry {
                let name = patch.named(&new.name)?;
                let mut cleared = export.cleared();
                cleared.class = patch.find(&new.cls)?;
                cleared.parent = patch.find(&new.sup)?;
                cleared.outer = patch.find(&new.outer)?;
                (cleared.name, cleared.number, cleared.flags) = (name.index, name.number, new.flags);
                entry = Some(cleared);
            }
            let stock = edit.stock.as_ref().or(edit.slot.as_ref().filter(|_| edit.same));
            let mut data = match (stock, &edit.bytes) {
                (Some(key), _) => patch.stock_data(edit, key, before.as_deref())?,
                (None, Some(bytes)) => hex(bytes)?,
                (None, None) => return unreadable("the recipe is damaged"),
            };
            for (place, text) in &edit.names {
                put_i32(&mut data, *place, patch.name(text)?)?;
            }
            for (place, object) in &edit.objects {
                put_i32(&mut data, *place, patch.find(object)?)?;
            }
            let net_index = match (edit.net_index, &before) {
                (Some(net_index), _) => net_index.to_le_bytes(),
                (None, Some(before)) if before.len() >= 4 => [before[0], before[1], before[2], before[3]],
                _ => return unreadable("the recipe is damaged"),
            };
            span(&mut data, 0, 4)?.copy_from_slice(&net_index);
            if let Some(entry) = entry {
                target.exports[at as usize - 1] = entry;
            }
            target.set_data(at, data)?;
        }
        Ok(())
    }
}
