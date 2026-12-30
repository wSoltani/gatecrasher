//! Reads the mod folders of one game. Folders are read when asked, never watched.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use walkdir::WalkDir;

use crate::game::{Edition, Game, ModRoot, RootKind};
use crate::ini::{Ini, bare_key, unquote};
use crate::modinfo::{self, ModInfo};
use crate::storage::{ModMeta, Source};
use crate::text;
use crate::workshop::Needed;

pub const WOTC_HIGHLANDER: &str = "X2WOTCCommunityHighlander";
pub const BASE_HIGHLANDER: &str = "X2CommunityHighlander";
/// The part of the War of the Chosen Highlander that a game with the Alien Hunters DLC also needs.
pub const ALIEN_HUNTERS_HIGHLANDER: &str = "DLC2CommunityHighlander";

/// The Workshop item of an edition's Highlander, where Gatecrasher knows it.
pub fn highlander_workshop_id(edition: Edition) -> Option<u64> {
    match edition {
        Edition::Base => None,
        Edition::Wotc => Some(1_134_256_495),
    }
}

pub fn highlander(edition: Edition) -> &'static str {
    match edition {
        Edition::Base => BASE_HIGHLANDER,
        Edition::Wotc => WOTC_HIGHLANDER,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RunGroup {
    First,
    #[default]
    Standard,
    Last,
}

/// What one mod's `XComGame.ini` tells the Community Highlander about a mod, usually itself.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Declaration {
    pub subject: String,
    pub display_name: Option<String>,
    pub required: Vec<String>,
    pub incompatible: Vec<String>,
    pub ignore_required: Vec<String>,
    pub run_before: Vec<String>,
    pub run_after: Vec<String>,
    pub run_group: RunGroup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassOverride {
    pub base_class: String,
    pub mod_class: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mod {
    /// The folder path; unique even when two folders hold the same DLC name.
    pub key: String,
    pub dlc_name: String,
    pub title: String,
    pub description: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub user_tags: Vec<String>,
    pub user_description: Option<String>,
    pub folder: PathBuf,
    pub source: Source,
    pub workshop_id: Option<u64>,
    pub version: Option<String>,
    pub requires_xpack: bool,
    pub image: Option<PathBuf>,
    pub size: u64,
    pub installed_at: Option<i64>,
    pub enabled: bool,
    pub broken: bool,
    /// The archive this mod came from is kept, so it can be reinstalled.
    pub has_archive: bool,
    pub uses_highlander: bool,
    pub config_files: Vec<String>,
    pub declarations: Vec<Declaration>,
    /// What the mod's Workshop page lists as required; `None` until the page has been read.
    pub needs: Option<Vec<Needed>>,
    /// How many texture mips the mod's cooked packages expect at another place than this game
    /// keeps them.
    pub misplaced_textures: u32,
    /// The mod's cooked packages that were read in full when its textures were looked at.
    pub read_packages: u32,
    /// The mod's cooked packages that could not be read in full, so nothing is known about
    /// their textures. Paths in the mod's folder.
    pub unread_packages: Vec<String>,
    pub overrides: Vec<ClassOverride>,
    /// Set when the folder couldn't be read; the row says so and the rest of the list still loads.
    pub error: Option<String>,
}

impl Mod {
    pub fn is(&self, dlc_name: &str) -> bool {
        self.dlc_name.eq_ignore_ascii_case(dlc_name)
    }

    pub fn removable(&self) -> bool {
        self.source != Source::Steam
    }
}

/// Folders directly under the game's mod folders that hold a `.XComMod` file.
pub fn mod_folders(roots: &[ModRoot]) -> Vec<(PathBuf, RootKind)> {
    let mut seen = HashSet::new();
    roots
        .iter()
        .flat_map(|root| {
            let folders = fs::read_dir(&root.path).into_iter().flatten().flatten().map(|entry| entry.path());
            folders.filter(|folder| folder.is_dir()).map(|folder| (folder, root.kind)).collect::<Vec<_>>()
        })
        .filter(|(folder, _)| modinfo::find_descriptor(folder).is_ok() && seen.insert(folder.clone()))
        .collect()
}

/// Folder sizes measured earlier in this session; walking every file is the slow part of a scan.
pub type SizeCache = Mutex<HashMap<PathBuf, u64>>;

fn cached_size(folder: &Path, sizes: &SizeCache) -> u64 {
    let known = sizes.lock().ok().and_then(|sizes| sizes.get(folder).copied());
    known.unwrap_or_else(|| {
        let size = folder_size(folder);
        if let Ok(mut sizes) = sizes.lock() {
            sizes.insert(folder.to_owned(), size);
        }
        size
    })
}

pub fn scan(game: &Game, enabled: &[String], meta: &HashMap<String, ModMeta>, sizes: &SizeCache) -> Vec<Mod> {
    let folders = mod_folders(&game.mod_roots);
    let enabled: HashSet<String> = enabled.iter().map(|name| name.to_lowercase()).collect();
    let workers = thread::available_parallelism().map_or(4, usize::from).min(8);
    let chunk = folders.len().div_ceil(workers).max(1);

    let mut mods: Vec<Mod> = thread::scope(|scope| {
        let readers: Vec<_> = folders
            .chunks(chunk)
            .map(|folders| {
                let (enabled, meta) = (&enabled, meta);
                scope.spawn(move || {
                    folders
                        .iter()
                        .map(|(folder, kind)| read(folder, *kind, enabled, meta, sizes))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        readers.into_iter().flat_map(|reader| reader.join().unwrap_or_default()).collect()
    });
    mods.sort_by_cached_key(|found| (found.title.to_lowercase(), found.key.clone()));
    mods
}

/// Reads one mod folder on its own, outside any game.
pub fn read_folder(folder: &Path) -> Mod {
    read(folder, RootKind::Custom, &HashSet::new(), &HashMap::new(), &SizeCache::default())
}

fn read(
    folder: &Path,
    kind: RootKind,
    enabled: &HashSet<String>,
    meta: &HashMap<String, ModMeta>,
    sizes: &SizeCache,
) -> Mod {
    let (info, error) = match ModInfo::read(folder) {
        Ok(info) => (info, None),
        Err(error) => {
            let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            (ModInfo { title: name.clone(), dlc_name: name, ..ModInfo::default() }, Some(error.to_string()))
        }
    };
    let known = meta.get(&info.dlc_name.to_lowercase()).cloned().unwrap_or_default();
    let textures = known.textures.clone().unwrap_or_default();
    let config = folder.join("Config");
    let game_ini = read_ini(&config, "XComGame.ini");
    let declarations = game_ini.as_ref().map(declarations).unwrap_or_default();
    // Steam names a subscribed mod's folder after its Workshop ID. The one in the mod's own file
    // can be another item's, such as the copy its author tested with.
    let subscribed = match kind {
        RootKind::Workshop => folder.file_name().and_then(|name| name.to_str()?.parse().ok()),
        _ => None,
    };
    let described = info.workshop_id.or(known.workshop_id);
    let workshop_id = subscribed.or(described);
    let needs = known.needs.filter(|_| known.needs_of.or(described) == workshop_id);
    let source = match kind {
        RootKind::Workshop => Source::Steam,
        _ => known.source.unwrap_or(if workshop_id.is_some() { Source::Workshop } else { Source::Manual }),
    };

    Mod {
        key: folder.to_string_lossy().into_owned(),
        image: info.image_path(folder),
        size: cached_size(folder, sizes),
        installed_at: known.installed_at.or_else(|| created(folder)),
        enabled: enabled.contains(&info.dlc_name.to_lowercase()),
        uses_highlander: game_ini.as_ref().is_some_and(|ini| uses_highlander(ini, &declarations)),
        config_files: config_files(folder),
        overrides: read_ini(&config, "XComEngine.ini").as_ref().map(overrides).unwrap_or_default(),
        version: known.version.or_else(|| game_ini.as_ref().and_then(highlander_version)),
        folder: folder.to_owned(),
        dlc_name: info.dlc_name,
        title: info.title,
        description: info.description,
        category: info.category,
        tags: info.tags,
        user_tags: known.tags,
        user_description: known.description,
        requires_xpack: info.requires_xpack,
        broken: known.broken,
        needs,
        misplaced_textures: textures.misplaced,
        read_packages: textures.read,
        unread_packages: textures.unread,
        has_archive: false,
        workshop_id,
        source,
        declarations,
        error,
    }
}

fn read_ini(config: &Path, name: &str) -> Option<Ini> {
    let file = fs::read_dir(config)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.file_name().is_some_and(|file| file.eq_ignore_ascii_case(name)))?;
    Some(Ini::parse(&text::read(&file).ok()?.text))
}

pub fn folder_size(folder: &Path) -> u64 {
    WalkDir::new(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

fn created(folder: &Path) -> Option<i64> {
    let meta = fs::metadata(folder).ok()?;
    let time = meta.created().or_else(|_| meta.modified()).ok()?;
    Some(time.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

fn config_files(folder: &Path) -> Vec<String> {
    let mut files: Vec<String> = WalkDir::new(folder.join("Config"))
        .max_depth(3)
        .into_iter()
        .flatten()
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry.path().extension().is_some_and(|extension| extension.eq_ignore_ascii_case("ini"))
        })
        .filter_map(|entry| {
            Some(entry.path().strip_prefix(folder).ok()?.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    files.sort_by_key(|file| file.to_lowercase());
    files
}

fn declarations(ini: &Ini) -> Vec<Declaration> {
    let mut found: Vec<Declaration> = Vec::new();
    for (section, key, value) in ini.entries() {
        let Some((subject, class)) = section.rsplit_once(' ') else { continue };
        if !["CHModDependency", "CHDLCRunOrder"].iter().any(|known| class.eq_ignore_ascii_case(known)) {
            continue;
        }
        if key.starts_with(['-', '!']) {
            continue;
        }
        let subject = subject.trim();
        let index = found
            .iter()
            .position(|declared| declared.subject.eq_ignore_ascii_case(subject))
            .unwrap_or_else(|| {
                found.push(Declaration { subject: subject.to_owned(), ..Declaration::default() });
                found.len() - 1
            });
        let declared = &mut found[index];
        let value = unquote(value).to_owned();
        match bare_key(key).to_ascii_lowercase().as_str() {
            "requiredmods" => declared.required.push(value),
            "incompatiblemods" => declared.incompatible.push(value),
            "ignorerequiredmods" => declared.ignore_required.push(value),
            "runbefore" => declared.run_before.push(value),
            "runafter" => declared.run_after.push(value),
            "displayname" => declared.display_name = Some(value),
            "runprioritygroup" => {
                declared.run_group = match value.to_ascii_uppercase().as_str() {
                    "RUN_FIRST" => RunGroup::First,
                    "RUN_LAST" => RunGroup::Last,
                    _ => RunGroup::Standard,
                }
            }
            _ => {}
        }
    }
    found
}

fn uses_highlander(ini: &Ini, declarations: &[Declaration]) -> bool {
    !declarations.is_empty()
        || ini.sections().any(|section| {
            let section = section.to_ascii_lowercase();
            section.starts_with("xcomgame.ch") || section.contains("highlander")
        })
}

fn highlander_version(ini: &Ini) -> Option<String> {
    const SECTION: &str = "XComGame.CHXComGameVersionTemplate";
    let part = |key: &str| ini.value(SECTION, key);
    Some(format!(
        "{}.{}.{}",
        part("MajorVersion")?,
        part("MinorVersion")?,
        part("PatchVersion").unwrap_or_else(|| "0".into())
    ))
}

fn overrides(ini: &Ini) -> Vec<ClassOverride> {
    ini.entries()
        .filter(|(_, key, _)| {
            !key.starts_with(['-', '!']) && bare_key(key).eq_ignore_ascii_case("ModClassOverrides")
        })
        .filter_map(|(_, _, value)| {
            let compact: String = value.chars().filter(|character| !character.is_whitespace()).collect();
            let field = |name: &str| {
                let lowered = compact.to_ascii_lowercase();
                let start = lowered.find(&format!("{}=", name.to_ascii_lowercase()))? + name.len() + 1;
                let rest = &compact[start..];
                let end = rest.find([',', ')']).unwrap_or(rest.len());
                Some(unquote(&rest[..end]).to_owned()).filter(|class| !class.is_empty())
            };
            Some(ClassOverride { base_class: field("BaseGameClass")?, mod_class: field("ModClass")? })
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;
    use crate::game::{LaunchMethod, LaunchOptions, Store, WriteMethod, default_mods_dir};

    /// A throwaway game install with a Documents config folder beside it.
    pub struct FakeGame {
        pub folder: tempfile::TempDir,
        pub game: Game,
    }

    impl FakeGame {
        pub fn new(edition: Edition) -> Self {
            let folder = tempfile::tempdir().unwrap();
            let root = folder.path().join("XCOM2");
            let mods = default_mods_dir(&root, edition);
            let config_dir = folder.path().join("Documents").join("Config");
            fs::create_dir_all(&mods).unwrap();
            fs::create_dir_all(&config_dir).unwrap();
            fs::create_dir_all(edition.exe(&root).parent().unwrap()).unwrap();
            fs::write(edition.exe(&root), "").unwrap();
            let game = Game {
                id: 1,
                store: Store::Steam,
                edition,
                root,
                config_dir,
                mod_roots: vec![ModRoot { path: mods, kind: RootKind::Default }],
                write_method: WriteMethod::User,
                launch_method: LaunchMethod::Direct,
                launch_options: LaunchOptions::default(),
                prefix: None,
                data_dir: None,
            };
            fs::create_dir_all(game.default_config_dir()).unwrap();
            fs::write(game.default_mod_options(), "[Engine.XComModOptions]\r\n").unwrap();
            Self { folder, game }
        }

        pub fn add_mod(&self, dlc_name: &str, descriptor: &str) -> PathBuf {
            self.add_mod_in(&self.game.default_mods_dir(), dlc_name, dlc_name, descriptor)
        }

        pub fn add_mod_in(&self, root: &Path, folder: &str, dlc_name: &str, descriptor: &str) -> PathBuf {
            let folder = root.join(folder);
            fs::create_dir_all(folder.join("Config")).unwrap();
            fs::write(folder.join(format!("{dlc_name}.XComMod")), format!("[mod]\r\n{descriptor}\r\n"))
                .unwrap();
            folder
        }

        pub fn scan(&self, enabled: &[&str]) -> Vec<Mod> {
            let enabled: Vec<String> = enabled.iter().map(|name| (*name).to_owned()).collect();
            scan(&self.game, &enabled, &HashMap::new(), &SizeCache::default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::FakeGame;
    use super::*;

    #[test]
    fn reads_mods_with_their_declarations_and_overrides() {
        let fake = FakeGame::new(Edition::Wotc);
        let folder = fake.add_mod("SquadMod", "Title=Squad Mod\r\npublishedFileId=77\r\nRequiresXPACK=true");
        fs::write(
            folder.join("Config/XComGame.ini"),
            "[SquadMod CHModDependency]\n+RequiredMods=\"X2WOTCCommunityHighlander\"\n+IncompatibleMods=\"OldSquad\"\nDisplayName=\"Squad\"\n[SquadMod CHDLCRunOrder]\n+RunAfter=\"Base\"\nRunPriorityGroup=RUN_LAST\n",
        )
        .unwrap();
        fs::write(
            folder.join("Config/XComEngine.ini"),
            "[Engine.Engine]\n+ModClassOverrides=(BaseGameClass=\"UIArmory_MainMenu\", ModClass=\"UIArmory_Squad\")\n",
        )
        .unwrap();
        fs::write(folder.join("ModPreview.jpg"), "image").unwrap();
        fake.add_mod("Alpha", "Title=alpha");

        let mods = fake.scan(&["squadmod"]);
        assert_eq!(mods.iter().map(|found| found.title.as_str()).collect::<Vec<_>>(), ["alpha", "Squad Mod"]);
        let squad = &mods[1];
        assert!(squad.enabled && squad.requires_xpack && squad.uses_highlander && !mods[0].enabled);
        assert_eq!(squad.source, Source::Workshop);
        assert_eq!(squad.config_files, ["Config/XComEngine.ini", "Config/XComGame.ini"]);
        assert_eq!(squad.image, Some(folder.join("ModPreview.jpg")));
        assert!(squad.size > 0);
        let declared = &squad.declarations[0];
        assert_eq!(declared.required, [WOTC_HIGHLANDER]);
        assert_eq!(declared.incompatible, ["OldSquad"]);
        assert_eq!(declared.run_after, ["Base"]);
        assert_eq!(declared.run_group, RunGroup::Last);
        assert_eq!(declared.display_name.as_deref(), Some("Squad"));
        assert_eq!(
            squad.overrides,
            [ClassOverride { base_class: "UIArmory_MainMenu".into(), mod_class: "UIArmory_Squad".into() }]
        );
    }

    #[test]
    fn steam_folders_and_remembered_details_set_the_source() {
        let mut fake = FakeGame::new(Edition::Wotc);
        let workshop = fake.folder.path().join("workshop");
        fake.add_mod_in(&workshop, "1134256495", "Highlander", "Title=Highlander");
        fake.add_mod("FromNexus", "Title=From Nexus");
        fake.game.mod_roots.push(ModRoot { path: workshop, kind: RootKind::Workshop });
        let meta = HashMap::from([(
            "fromnexus".to_owned(),
            ModMeta {
                source: Some(Source::Nexus),
                tags: vec!["fav".into()],
                description: Some("Mine".into()),
                ..ModMeta::default()
            },
        )]);

        let mods = scan(&fake.game, &[], &meta, &SizeCache::default());
        assert_eq!(mods[0].source, Source::Nexus);
        assert_eq!(mods[0].user_tags, ["fav"]);
        assert_eq!(mods[0].user_description.as_deref(), Some("Mine"));
        assert_eq!(mods[1].source, Source::Steam);
        assert!(!mods[1].removable());
    }

    #[test]
    fn a_subscribed_mod_goes_by_its_folders_workshop_id() {
        let mut fake = FakeGame::new(Edition::Wotc);
        let workshop = fake.folder.path().join("workshop");
        fake.add_mod_in(&workshop, "42", "Wrong", "Title=Wrong\r\npublishedFileId=7");
        fake.add_mod("Local", "Title=Local\r\npublishedFileId=9");
        fake.game.mod_roots.push(ModRoot { path: workshop, kind: RootKind::Workshop });
        let read = |needs_of| {
            let meta = ModMeta { needs: Some(Vec::new()), needs_of, ..ModMeta::default() };
            let meta = HashMap::from([("wrong".to_owned(), meta.clone()), ("local".to_owned(), meta)]);
            scan(&fake.game, &[], &meta, &SizeCache::default())
        };

        let mods = read(None);
        assert_eq!(mods[0].workshop_id, Some(9));
        assert!(mods[0].needs.is_some());
        assert_eq!(mods[1].workshop_id, Some(42));
        assert_eq!(mods[1].needs, None, "they were read from the wrong page");
        assert!(read(Some(42))[1].needs.is_some());
    }

    #[test]
    fn reads_the_highlander_version_from_its_config() {
        let ini = Ini::parse(
            "[XComGame.CHXComGameVersionTemplate]\nMajorVersion = 1\nMinorVersion = 28\nPatchVersion = 3\n",
        );
        assert_eq!(highlander_version(&ini).as_deref(), Some("1.28.3"));
    }
}
