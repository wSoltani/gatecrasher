//! Windows copies of the game that run on Linux through Proton or Wine keep their settings
//! inside a Wine prefix, a folder that holds the game's own `C:` drive.

use std::fs;
use std::path::{Component, Path, PathBuf};

const DRIVE_C: &str = "drive_c";
/// The Windows user Proton creates in every prefix.
const PROTON_USER: &str = "steamuser";

/// The prefix itself, the folder that holds `drive_c`. Proton keeps it in a `pfx` folder.
pub fn resolve(folder: &Path) -> PathBuf {
    let nested = folder.join("pfx");
    if !folder.join(DRIVE_C).is_dir() && nested.join(DRIVE_C).is_dir() { nested } else { folder.to_owned() }
}

/// The prefix a path lies in.
pub fn prefix_of(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|folder| folder.file_name().is_some_and(|name| name == DRIVE_C))
        .and_then(Path::parent)
        .map(Path::to_owned)
}

/// The Windows user folder the game uses: the one already in use, or Proton's before the
/// game has run for the first time.
pub fn user_dir(prefix: &Path) -> PathBuf {
    let users = prefix.join(DRIVE_C).join("users");
    let in_use = fs::read_dir(&users)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|user| {
            user.join("Documents").is_dir()
                && !user.file_name().is_some_and(|name| name.eq_ignore_ascii_case("public"))
        })
        .min_by_key(|user| (!user.ends_with(PROTON_USER), user.clone()));
    in_use.unwrap_or_else(|| users.join(PROTON_USER))
}

/// `My Games` inside the prefix, where the game keeps its ini files and logs.
pub fn my_games(prefix: &Path) -> PathBuf {
    user_dir(prefix).join("Documents").join("My Games")
}

/// `%APPDATA%` inside the prefix.
pub fn app_data(prefix: &Path) -> PathBuf {
    user_dir(prefix).join("AppData").join("Roaming")
}

/// How the game, running in `prefix`, names a folder of this computer. Wine shows the prefix's
/// own drive as `C:` and the whole Linux file system as `Z:`.
pub fn windows_path(prefix: &Path, path: &Path) -> String {
    let (mut text, rest) = match path.strip_prefix(prefix.join(DRIVE_C)) {
        Ok(rest) => (String::from("C:"), rest),
        Err(_) => (String::from("Z:"), path),
    };
    for part in rest.components() {
        if let Component::Normal(part) = part {
            text.push('\\');
            text.push_str(&part.to_string_lossy());
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_proton_prefix_and_its_user() {
        let folder = tempfile::tempdir().unwrap();
        let compat = folder.path().join("compatdata").join("268500");
        let prefix = compat.join("pfx");
        assert_eq!(resolve(&compat), compat);
        fs::create_dir_all(prefix.join("drive_c/users/Public/Documents")).unwrap();
        assert_eq!(resolve(&compat), prefix);
        assert_eq!(user_dir(&prefix), prefix.join("drive_c/users/steamuser"));

        fs::create_dir_all(prefix.join("drive_c/users/deck/Documents")).unwrap();
        assert_eq!(my_games(&prefix), prefix.join("drive_c/users/deck/Documents/My Games"));
        fs::create_dir_all(prefix.join("drive_c/users/steamuser/Documents")).unwrap();
        assert_eq!(app_data(&prefix), prefix.join("drive_c/users/steamuser/AppData/Roaming"));
    }

    #[test]
    fn knows_which_prefix_a_path_is_in() {
        let prefix = Path::new("/home/deck/Games/Heroic/Prefixes/XCOM 2/pfx");
        let config = prefix.join("drive_c/users/steamuser/Documents/My Games/XCOM2 Epic");
        assert_eq!(prefix_of(&config).as_deref(), Some(prefix));
        assert_eq!(prefix_of(Path::new("/home/deck/Documents")), None);
    }

    #[test]
    fn names_folders_as_the_game_sees_them() {
        let prefix = Path::new("/home/deck/.local/share/Steam/steamapps/compatdata/268500/pfx");
        assert_eq!(windows_path(prefix, &prefix.join("drive_c/Mods")), "C:\\Mods");
        assert_eq!(
            windows_path(prefix, Path::new("/run/media/deck/SD/Mods")),
            "Z:\\run\\media\\deck\\SD\\Mods"
        );
    }
}
