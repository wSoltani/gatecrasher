use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const STEAM_APP_ID: &str = "268500";
pub const EPIC_APP_NAME: &str = "3be3c4d681bc46b3b8b26c5df3ae0a18";
pub const GOG_PRODUCT_ID: &str = "1482002159";
pub const EXE_NAME: &str = "XCom2.exe";
pub const WOTC_FOLDER: &str = "XCom2-WarOfTheChosen";

macro_rules! text_enum {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Store {
    Steam,
    Epic,
    Gog,
    Other,
}
text_enum!(Store { Steam => "steam", Epic => "epic", Gog => "gog", Other => "other" });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Edition {
    Base,
    Wotc,
}
text_enum!(Edition { Base => "base", Wotc => "wotc" });

impl Edition {
    pub const ALL: [Self; 2] = [Self::Base, Self::Wotc];

    /// The folder that holds the game's `XComGame` folder in a Windows copy.
    pub fn game_dir(self, root: &Path) -> PathBuf {
        match self {
            Self::Base => root.to_owned(),
            Self::Wotc => root.join(WOTC_FOLDER),
        }
    }

    /// The game itself: `XCom2.exe`, or the app on a Mac.
    pub fn exe(self, root: &Path) -> PathBuf {
        if self.is_feral(root) {
            return root.join(crate::feral::app(self));
        }
        let windows = match self {
            Self::Base => root.to_owned(),
            Self::Wotc => root.join(WOTC_FOLDER),
        };
        windows.join("Binaries").join("Win64").join(EXE_NAME)
    }

    /// Whether this is Feral's Mac port of the game.
    pub fn is_feral(self, root: &Path) -> bool {
        cfg!(target_os = "macos") && root.join(crate::feral::app(self)).is_dir()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Base => "XCOM 2",
            Self::Wotc => "War of the Chosen",
        }
    }

    fn documents_folder(self) -> &'static str {
        match self {
            Self::Base => "XCOM2",
            Self::Wotc => "XCOM2 War of the Chosen",
        }
    }

    /// Where a store's build keeps this edition's own ini files, inside `My Games`.
    pub fn user_config_dir(self, store: Store, my_games: &Path) -> PathBuf {
        let base = match store {
            Store::Epic => my_games.join("XCOM2 Epic"),
            Store::Steam | Store::Gog | Store::Other => my_games.to_owned(),
        };
        base.join(self.documents_folder()).join("XComGame").join("Config")
    }
}

pub fn my_games() -> PathBuf {
    dirs::document_dir()
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Documents"))
        .join("My Games")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WriteMethod {
    /// `XComModOptions.ini` in the user's Documents, as the Alternative Mod Launcher does.
    #[default]
    User,
    /// `DefaultModOptions.ini` in the game folder, as Vortex does.
    Default,
}
text_enum!(WriteMethod { User => "user", Default => "default" });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchMethod {
    #[default]
    Direct,
    Store,
}
text_enum!(LaunchMethod { Direct => "direct", Store => "store" });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RootKind {
    /// `XComGame\Mods` inside the game folder, which the game always reads.
    Default,
    /// Steam's Workshop folder for XCOM 2.
    Workshop,
    Custom,
}
text_enum!(RootKind { Default => "default", Workshop => "workshop", Custom => "custom" });

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModRoot {
    pub path: PathBuf,
    pub kind: RootKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchOptions {
    pub flags: Vec<String>,
    pub language: Option<String>,
    pub extra: String,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self { flags: vec!["-review".into(), "-noRedScreens".into()], language: None, extra: String::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: i64,
    pub store: Store,
    pub edition: Edition,
    pub root: PathBuf,
    pub config_dir: PathBuf,
    pub mod_roots: Vec<ModRoot>,
    pub write_method: WriteMethod,
    pub launch_method: LaunchMethod,
    pub launch_options: LaunchOptions,
    /// The Wine prefix this Windows copy runs in on Linux, going by where its settings are.
    pub prefix: Option<PathBuf>,
    /// The folder that holds `XComGame` in Feral's Mac port, found or chosen when it was added.
    pub data_dir: Option<PathBuf>,
}

impl Game {
    /// The folder that holds the game's `XComGame` folder.
    pub fn game_dir(&self) -> PathBuf {
        self.data_dir.clone().unwrap_or_else(|| self.edition.game_dir(&self.root))
    }

    pub fn exe(&self) -> PathBuf {
        self.edition.exe(&self.root)
    }

    pub fn is_feral(&self) -> bool {
        self.edition.is_feral(&self.root)
    }

    pub fn default_config_dir(&self) -> PathBuf {
        self.game_dir().join("XComGame").join("Config")
    }

    /// Whether the game's own files belong to Feral's Mac port, whose options window manages mods too.
    pub fn is_managed_by_feral(&self) -> bool {
        self.data_dir.is_some()
    }

    /// The game's own cooked packages.
    pub fn cooked_dir(&self) -> PathBuf {
        self.game_dir().join("XComGame").join(crate::epic_patch::COOKED)
    }

    /// Whether the Epic build's sign-in keeps the Community Highlander from loading unpatched.
    pub fn needs_epic_patch(&self) -> bool {
        self.store == Store::Epic && self.edition == Edition::Wotc
    }

    /// Whether mods can expect the game's textures at other places than this copy keeps them.
    /// Mods are cooked against the Steam version; the Epic one arranges its texture files anew.
    /// Whether GOG's match Steam's is unknown, and a copy whose textures match finds nothing.
    pub fn arranges_textures_anew(&self) -> bool {
        matches!(self.store, Store::Epic | Store::Gog)
    }

    /// Whether the Alien Hunters DLC, which the game knows as `DLC_2`, is installed.
    pub fn has_alien_hunters(&self) -> bool {
        self.game_dir().join("XComGame").join("DLC").join("DLC_2").is_dir()
    }

    pub fn default_mods_dir(&self) -> PathBuf {
        mods_dir_in(&self.game_dir())
    }

    pub fn default_mod_options(&self) -> PathBuf {
        self.default_config_dir().join("DefaultModOptions.ini")
    }

    pub fn user_mod_options(&self) -> PathBuf {
        self.config_dir.join("XComModOptions.ini")
    }

    pub fn default_engine_ini(&self) -> PathBuf {
        self.default_config_dir().join("DefaultEngine.ini")
    }

    pub fn user_engine_ini(&self) -> PathBuf {
        self.config_dir.join("XComEngine.ini")
    }

    pub fn launch_log(&self) -> PathBuf {
        self.config_dir.parent().unwrap_or(&self.config_dir).join("Logs").join("Launch.log")
    }

    /// The file the enabled list is written to.
    pub fn mod_options(&self) -> PathBuf {
        match self.write_method {
            WriteMethod::User => self.user_mod_options(),
            WriteMethod::Default => self.default_mod_options(),
        }
    }

    /// The folder new mods are installed into: the first one that isn't Steam's.
    pub fn install_root(&self) -> PathBuf {
        self.mod_roots
            .iter()
            .find(|root| root.kind != RootKind::Workshop)
            .map_or_else(|| self.default_mods_dir(), |root| root.path.clone())
    }
}

pub fn default_mods_dir(root: &Path, edition: Edition) -> PathBuf {
    mods_dir_in(&edition.game_dir(root))
}

pub fn mods_dir_in(game_dir: &Path) -> PathBuf {
    game_dir.join("XComGame").join("Mods")
}
