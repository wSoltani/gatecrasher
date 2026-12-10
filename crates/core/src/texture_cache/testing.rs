//! A small game and a mod cooked against another arrangement of its texture files, for tests.

use std::fs;
use std::path::Path;

use super::COOKER_DATA;
use crate::upk::testing::{Draft, Object, chunked, string_bytes};

const COOKED: u32 = 0x8;
const NAMES: [&str; 18] = [
    "None",
    "Core",
    "Class",
    "Texture2D",
    "Package",
    "Pack",
    "Base",
    "Own",
    "Odd",
    "TextureFileCacheName",
    "NameProperty",
    "SRGB",
    "BoolProperty",
    "Textures_XPACK_",
    "Textures_Mod_DLCTFC_XPACK_",
    "PersistentCookerData",
    "Engine",
    "Default__Texture2D",
];
const ELSEWHERE: i32 = 0x101;

fn name(text: &str) -> i32 {
    NAMES.iter().position(|known| *known == text).unwrap() as i32
}

fn ints(out: &mut Vec<u8>, values: &[i32]) {
    for value in values {
        out.extend(value.to_le_bytes());
    }
}

/// A texture's data: a flag and its cache file as properties, no source art, then the mips,
/// each with its flags, element count, size and offset.
fn texture(cache: &str, mips: &[[i32; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    ints(&mut out, &[-1, name("SRGB"), 0, name("BoolProperty"), 0, 0, 0]);
    out.push(1);
    ints(&mut out, &[name("TextureFileCacheName"), 0, name("NameProperty"), 0, 8, 0, name(cache), 0]);
    ints(&mut out, &[name("None"), 0, 0, 0, 0, 0, mips.len() as i32]);
    for mip in mips {
        ints(&mut out, mip);
        if mip[0] & 0x21 == 0 {
            out.resize(out.len() + mip[2] as usize, 0xAB);
        }
        ints(&mut out, &[64, 64]);
    }
    out
}

/// A package with the group `Pack` and the textures in it.
fn package(flags: u32, textures: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let group =
        Object { class: -2, outer: 0, name: name("Pack"), number: 0, flags: Object::PLAIN, data: vec![] };
    let mut objects = vec![group];
    for (texture, data) in textures {
        let flags = if texture.starts_with("Default__") { Object::CLASS_DEFAULT } else { Object::PLAIN };
        objects.push(Object {
            class: -1,
            outer: 1,
            name: name(texture),
            number: 0,
            flags,
            data: data.clone(),
        });
    }
    let import = |class: &str| [name("Core"), 0, name("Class"), 0, 0, name(class), 0];
    Draft { flags, names: NAMES.to_vec(), imports: vec![import("Texture2D"), import("Package")], objects }
        .build()
}

/// Where the game keeps `Pack.Base`: both mips in `Textures_XPACK_`. It also lists `Pack.Odd`,
/// with more elements than the mod's texture of that name has.
fn cooker_data() -> Vec<u8> {
    let mut data = Vec::new();
    ints(&mut data, &[-1, name("None"), 0]);
    ints(&mut data, &[1]);
    data.extend(string_bytes("Core"));
    ints(&mut data, &[1]);
    data.extend(string_bytes("Core.Object"));
    data.extend(string_bytes("Class"));
    ints(&mut data, &[1]);
    data.extend(string_bytes("INT"));
    ints(&mut data, &[1]);
    data.extend(string_bytes("Startup"));
    ints(&mut data, &[0, 0, 0]);
    let places = [
        ("Pack.Base.MipLevel_0", 4096, 5000, 900),
        ("Pack.Base.MipLevel_1", 1024, 4700, 300),
        ("Pack.Odd.MipLevel_0", 8192, 100, 50),
    ];
    ints(&mut data, &[places.len() as i32]);
    for (key, elements, offset, size) in places {
        data.extend(string_bytes(key));
        ints(&mut data, &[ELSEWHERE, elements, offset, size, name("Textures_XPACK_"), 0]);
    }
    let import = [name("Core"), 0, name("Class"), 0, 0, name("PersistentCookerData"), 0];
    let object = Object {
        class: -1,
        outer: 0,
        name: name("PersistentCookerData"),
        number: 0,
        flags: Object::PLAIN,
        data,
    };
    Draft { flags: COOKED, names: NAMES.to_vec(), imports: vec![import], objects: vec![object] }.build()
}

fn base(first_offset: i32) -> Vec<u8> {
    texture(
        "Textures_XPACK_",
        &[[ELSEWHERE, 4096, 900, first_offset], [ELSEWHERE, 1024, 300, 4700], [0, 16, 16, 0]],
    )
}

/// Writes the game's cooker data and its `Engine` package into its cooked folder.
pub fn write_game(cooked: &Path) {
    fs::create_dir_all(cooked).unwrap();
    fs::write(cooked.join(COOKER_DATA), cooker_data()).unwrap();
    fs::write(cooked.join("Engine.upk"), package(COOKED, &[("Base", base(5000))])).unwrap();
}

/// A cooked mod package: `Pack.Base` with its largest mip expected at 7000 where the game keeps
/// it at 5000, a texture in the mod's own cache file, and one the game lists differently.
pub fn mod_package(in_chunks: bool) -> Vec<u8> {
    let own = texture("Textures_Mod_DLCTFC_XPACK_", &[[ELSEWHERE, 4096, 800, 7000]]);
    let odd = texture("Textures_XPACK_", &[[ELSEWHERE, 4096, 50, 7000]]);
    let plain = package(COOKED, &[("Base", base(7000)), ("Own", own), ("Odd", odd)]);
    if in_chunks { chunked(&plain, 100) } else { plain }
}

/// The same content as `mod_package`, as the editor saves it: nothing the cooker made.
pub fn uncooked_package() -> Vec<u8> {
    package(0, &[("Base", base(7000))])
}

/// `mod_package` after its one misplaced mip was corrected, never compressed.
pub fn corrected_package() -> Vec<u8> {
    let own = texture("Textures_Mod_DLCTFC_XPACK_", &[[ELSEWHERE, 4096, 800, 7000]]);
    let odd = texture("Textures_XPACK_", &[[ELSEWHERE, 4096, 50, 7000]]);
    package(COOKED, &[("Base", base(5000)), ("Own", own), ("Odd", odd)])
}

/// The class's default object, as the package that defines the class holds it: properties and
/// no mips.
fn class_default() -> Vec<u8> {
    let mut out = Vec::new();
    ints(&mut out, &[-1, name("None"), 0]);
    out
}

/// A cooked package whose textures are all where the game keeps them, with the class's default
/// object beside them.
pub fn defining_package() -> Vec<u8> {
    package(COOKED, &[("Base", base(5000)), ("Default__Texture2D", class_default())])
}

/// `mod_package` with a texture whose data ends before its mips.
pub fn cut_texture_package() -> Vec<u8> {
    let cut = texture("Textures_XPACK_", &[[ELSEWHERE, 4096, 50, 7000]])[..40].to_vec();
    package(COOKED, &[("Base", base(7000)), ("Odd", cut)])
}
