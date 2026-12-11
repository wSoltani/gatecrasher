//! Reads what `Launch.log` says about a session that ended in a crash.
//!
//! Only the lines the game writes when it stops are evidence. A mod is named when those lines
//! point into its folder or name one of its script packages; mod names elsewhere in the log are
//! startup chatter and say nothing about the crash.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::game::Game;
use crate::library::Mod;
use crate::text;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Crash {
    /// What the game said when it stopped.
    #[serde(default)]
    pub error: Option<String>,
    /// DLC name of the mod the crash lines point at.
    #[serde(default)]
    pub culprit: Option<String>,
    #[serde(default)]
    pub cause: Option<Cause>,
    pub log: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cause {
    /// The game failed reading one of its own texture files on a copy whose textures sit at
    /// other places than mods built for Steam expect.
    SteamTextures,
}

const MARKERS: [&str; 4] = ["critical error", "apperror called", "fatal error", "assertion failed"];
const LEAD_IN_SECONDS: f64 = 2.0;
const ERROR_LENGTH: usize = 240;

/// Reads `Launch.log` after a session and reports a crash when the log says so.
pub fn after(game: &Game, started: SystemTime, enabled: &[Mod]) -> Option<Crash> {
    let log = game.launch_log();
    let written = fs::metadata(&log).and_then(|meta| meta.modified()).ok()?;
    if written < started {
        return None;
    }
    let contents = text::read(&log).ok()?.text;
    let lines: Vec<&str> = contents.lines().collect();
    let (block, error) = crash_lines(&lines)?;
    let evidence = block.join("\n").to_lowercase().replace('/', "\\");
    let culprit = culprit(&evidence, enabled, &game.cooked_dir());
    let cause = (game.arranges_textures_anew()
        && evidence.contains(".tfc")
        && (evidence.contains("data corruption") || evidence.contains("i/o failure")))
    .then_some(Cause::SteamTextures);
    Some(Crash { error, culprit, cause, log })
}

/// The lines the game wrote as it stopped (warnings just before, the error, its details), and
/// the error in a sentence.
fn crash_lines<'a>(lines: &[&'a str]) -> Option<(Vec<&'a str>, Option<String>)> {
    let first = lines.iter().position(|line| {
        let lowered = line.to_lowercase();
        MARKERS.iter().any(|marker| lowered.contains(marker))
    })?;
    let at = seconds(lines[first]);
    let mut start = first;
    while start > 0 {
        let line = lines[start - 1];
        let close = matches!((seconds(line), at), (Some(then), Some(now)) if now - then <= LEAD_IN_SECONDS);
        if !close || !(level(line) == Some("Warning") || level(line) == Some("Error")) {
            break;
        }
        start -= 1;
    }
    let end = lines[first + 1..]
        .iter()
        .position(|line| level(line).is_some_and(|level| level != "Critical"))
        .map_or(lines.len(), |offset| first + 1 + offset);
    Some((lines[start..end].to_vec(), error(&lines[first..end])))
}

fn error(block: &[&str]) -> Option<String> {
    let first = block.first()?;
    let lowered = first.to_lowercase();
    let said = lowered.find("apperror called:").map_or_else(
        || first.split_once(": ").map_or(*first, |(_, rest)| rest),
        |at| &first[at + "apperror called:".len()..],
    );
    let said = said.trim();
    let wrapper = said.to_lowercase().starts_with("assertion failed: apperrorf");
    let chosen = if wrapper || said.is_empty() {
        block[1..].iter().map(|line| line.trim()).find(|line| !line.is_empty() && level(line).is_none())?
    } else {
        said
    };
    Some(chosen.chars().take(ERROR_LENGTH).collect())
}

/// The mod whose folder or script package shows up first in the crash lines.
fn culprit(evidence: &str, enabled: &[Mod], cooked: &Path) -> Option<String> {
    enabled
        .iter()
        .filter_map(|found| {
            let folder = folder_mention(evidence, &found.folder);
            let package = packages(&found.folder, cooked)
                .iter()
                .filter_map(|package| package_mention(evidence, package))
                .min();
            folder.into_iter().chain(package).min().map(|at| (at, &found.dlc_name))
        })
        .min_by_key(|(at, _)| *at)
        .map(|(_, name)| name.clone())
}

/// Where `…\<root>\<folder>\` shows up, so a relative path in the log still matches.
fn folder_mention(evidence: &str, folder: &Path) -> Option<usize> {
    let name = folder.file_name()?.to_string_lossy().to_lowercase();
    let root = folder.parent()?.file_name()?.to_string_lossy().to_lowercase();
    evidence.find(&format!("\\{root}\\{name}\\"))
}

/// The script packages a mod ships, leaving out any the game itself has.
fn packages(folder: &Path, cooked: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder.join("Script")) else { return Vec::new() };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("u")))
        .filter_map(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
        .filter(|stem| {
            !["u", "upk"].iter().any(|extension| cooked.join(format!("{stem}.{extension}")).is_file())
        })
        .map(|stem| stem.to_lowercase())
        .collect()
}

/// Where `<package>.` starts a qualified name, as in `Function LW_Overhaul.X2Foo:Bar`.
fn package_mention(evidence: &str, package: &str) -> Option<usize> {
    let wanted = format!("{package}.");
    evidence.match_indices(&wanted).map(|(at, _)| at).find(|&at| {
        let before = evidence[..at].chars().next_back();
        let after = evidence[at + wanted.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '\\')
            && after.is_some_and(|c| c.is_alphabetic() || c == '_')
    })
}

/// `[0037.38] Critical: …` gives 37.38.
fn seconds(line: &str) -> Option<f64> {
    line.strip_prefix('[')?.split_once(']')?.0.parse().ok()
}

/// `[0037.38] Critical: …` gives `Critical`. Lines that carry on a message have none.
fn level(line: &str) -> Option<&str> {
    let (_, rest) = line.strip_prefix('[')?.split_once("] ")?;
    let (level, _) = rest.split_once(':')?;
    (!level.is_empty() && !level.contains(' ')).then_some(level)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::game::{Edition, Store};
    use crate::library::SizeCache;
    use crate::library::fixtures::FakeGame;

    const LONG_WAR: &str = "\
[0008.06] Log: Checking DLC installation for D:\\Games\\XComGame\\Mods\\X2WOTCCommunityHighlander ...
[0015.84] X2WOTCCommunityHighlander:   XComGame -- v1.32.0
[0035.61] Log: Test Timing Op 3 = 0.006821
[0037.05] Warning: Warning, Detected data corruption [header] trying to read 65536 bytes at offset 292853533 from '..\\..\\XComGame\\CookedPCConsole\\CharTextures-a_XPACK_.tfc'. Please delete file and recook.
[0037.38] Critical: appError called: Assertion failed: appErrorf [File:D:\\Src\\Core\\Src\\UnVcWin32.cpp] [Line: 158]
I/O failure operating on '..\\..\\XComGame\\CookedPCConsole\\CharTextures-a_XPACK_.tfc'
Stack: Address = 0x387a5d3c (filename not found) [in D:\\Games\\XCom2.exe]

[0037.38] Critical: Windows GetLastError: The operation completed successfully. (0)
[0037.38] Log: GIsGuarded is true
";

    fn session(store: Store, log: &str, mods: &[&str]) -> (FakeGame, Vec<Mod>) {
        let mut fake = FakeGame::new(Edition::Wotc);
        fake.game.store = store;
        for name in mods {
            fake.add_mod(name, "RequiresXPACK=true");
        }
        let path = fake.game.launch_log();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, log).unwrap();
        let enabled: Vec<String> = mods.iter().map(|name| (*name).to_owned()).collect();
        let found = crate::library::scan(&fake.game, &enabled, &HashMap::new(), &SizeCache::default());
        (fake, found)
    }

    fn read(fake: &FakeGame, mods: &[Mod]) -> Option<Crash> {
        after(&fake.game, SystemTime::now() - std::time::Duration::from_secs(5), mods)
    }

    #[test]
    fn a_clean_exit_or_an_older_log_is_no_crash() {
        let (fake, mods) =
            session(Store::Steam, "[0001.00] Log: loading First\n[0002.00] Exit: Exiting.\n", &["First"]);
        assert_eq!(read(&fake, &mods), None);
        let (fake, mods) = session(Store::Steam, LONG_WAR, &[]);
        assert_eq!(after(&fake.game, SystemTime::now() + std::time::Duration::from_secs(60), &mods), None);
    }

    #[test]
    fn a_mod_named_only_outside_the_crash_lines_is_not_blamed() {
        let (fake, mods) =
            session(Store::Epic, LONG_WAR, &["X2WOTCCommunityHighlander", "LongWarOfTheChosen"]);
        let crash = read(&fake, &mods).unwrap();
        assert_eq!(crash.culprit, None);
        assert_eq!(crash.cause, Some(Cause::SteamTextures));
        assert_eq!(
            crash.error.as_deref(),
            Some("I/O failure operating on '..\\..\\XComGame\\CookedPCConsole\\CharTextures-a_XPACK_.tfc'")
        );
    }

    #[test]
    fn a_texture_read_failure_is_only_put_down_to_steam_textures_on_epic() {
        let (fake, mods) = session(Store::Steam, LONG_WAR, &[]);
        assert_eq!(read(&fake, &mods).unwrap().cause, None);
    }

    #[test]
    fn a_path_into_a_mod_folder_names_that_mod() {
        let log = "[0040.00] Log: Mods\\Other loaded\n\
[0041.00] Critical: appError called: Assertion failed: appErrorf [File:x.cpp] [Line: 158]\n\
I/O failure operating on '..\\..\\XComGame\\Mods\\Broken\\CookedPCConsole\\Thing.upk'\n";
        let (fake, mods) = session(Store::Steam, log, &["Other", "Broken"]);
        let crash = read(&fake, &mods).unwrap();
        assert_eq!(crash.culprit.as_deref(), Some("Broken"));
    }

    #[test]
    fn a_script_package_in_the_crash_lines_names_its_mod() {
        let log = "[0050.00] Critical: appError called: Runaway loop detected (over 10000000 iterations)\n\
Script call stack:\n\tFunction SquadThing.UISquad:Refresh\n\tFunction XComGame.XComGameState:Tick\n\
[0050.10] Log: Exiting\n";
        let (fake, mods) = session(Store::Steam, log, &["Squad", "Other"]);
        let folder = |name: &str| mods.iter().find(|found| found.dlc_name == name).unwrap().folder.clone();
        let script = folder("Squad").join("Script");
        fs::create_dir_all(&script).unwrap();
        fs::write(script.join("SquadThing.u"), "").unwrap();
        let other = folder("Other").join("Script");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("XComGame.u"), "").unwrap();
        fs::create_dir_all(fake.game.cooked_dir()).unwrap();
        fs::write(fake.game.cooked_dir().join("XComGame.u"), "").unwrap();

        let crash = read(&fake, &mods).unwrap();
        assert_eq!(crash.culprit.as_deref(), Some("Squad"));
        assert_eq!(crash.error.as_deref(), Some("Runaway loop detected (over 10000000 iterations)"));
    }

    #[test]
    fn package_names_match_only_as_whole_names() {
        assert_eq!(package_mention("function lw_overhaul.x2foo:bar", "lw_overhaul"), Some(9));
        assert_eq!(package_mention("function mylw_overhaul.x2foo:bar", "lw_overhaul"), None);
        assert_eq!(package_mention("loaded lw_overhaul.u", "lw_overhaul"), Some(7));
        assert_eq!(package_mention("loaded lw_overhaul. done", "lw_overhaul"), None);
    }

    #[test]
    fn a_crash_stored_by_an_older_version_still_reads() {
        let old: Crash = serde_json::from_str(r#"{"lastMod":"A","log":"Launch.log"}"#).unwrap();
        assert_eq!(old, Crash { error: None, culprit: None, cause: None, log: "Launch.log".into() });
    }
}
