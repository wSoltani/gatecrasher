//! The mods ticked in the game's own launcher. A store that starts the game through that
//! launcher gets the game's mod list rewritten from these ticks at every start, so they have
//! to say what Gatecrasher says.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::game::Edition;

const ROOT_END: &str = "</ModListSaver>";
const LINE_END: &str = "\r\n";

/// The file in this computer's `%APPDATA%`. Only Windows has one.
pub fn file() -> Option<PathBuf> {
    if cfg!(windows) { Some(file_in(&dirs::config_dir()?)) } else { None }
}

pub fn file_in(app_data: &Path) -> PathBuf {
    app_data.join("ModLauncherWPF").join("ModData_XPAC").join("mod_data.xml")
}

fn element(edition: Edition) -> &'static str {
    match edition {
        Edition::Base => "EnabledBaseMods",
        Edition::Wotc => "EnabledWOTCMods",
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The launcher stores names in capitals.
fn list(element: &str, names: &[String]) -> String {
    if names.is_empty() {
        return format!("<{element} />");
    }
    let mut xml = format!("<{element}>{LINE_END}");
    for name in names {
        xml.push_str(&format!("    <string>{}</string>{LINE_END}", escape(&name.to_uppercase())));
    }
    xml.push_str(&format!("  </{element}>"));
    xml
}

fn span(xml: &str, element: &str) -> Option<Range<usize>> {
    let opening = format!("<{element}");
    let start = xml.match_indices(&opening).map(|(at, _)| at).find(|at| {
        xml[at + opening.len()..].starts_with(|next: char| next == '>' || next == '/' || next.is_whitespace())
    })?;
    let opened = start + xml[start..].find('>')? + 1;
    if xml[..opened].ends_with("/>") {
        return Some(start..opened);
    }
    let closing = format!("</{element}>");
    Some(start..opened + xml[opened..].find(&closing)? + closing.len())
}

fn with_list(xml: &str, element: &str, list: &str) -> Option<String> {
    if let Some(span) = span(xml, element) {
        return Some(format!("{}{list}{}", &xml[..span.start], &xml[span.end..]));
    }
    let end = xml.rfind(ROOT_END)?;
    Some(format!("{}  {list}{LINE_END}{}", &xml[..end], &xml[end..]))
}

fn fresh(edition: Edition) -> String {
    let mode = match edition {
        Edition::Base => "",
        Edition::Wotc => "  <CurrentMode>Expansion1</CurrentMode>\r\n",
    };
    format!(
        "<?xml version=\"1.0\"?>\r\n\
         <ModListSaver xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\r\n\
         {mode}  <ModsDisabled>false</ModsDisabled>\r\n\
         {ROOT_END}"
    )
}

/// Ticks exactly `names` for one edition and leaves the rest of the file as the launcher wrote it.
pub fn write(file: &Path, edition: Edition, names: &[String]) -> Result<()> {
    let element = element(edition);
    let list = list(element, names);
    let current = fs::read_to_string(file).ok();
    let updated = current
        .as_deref()
        .and_then(|xml| with_list(xml, element, &list))
        .or_else(|| with_list(&fresh(edition), element, &list))
        .unwrap_or_default();
    if current.as_deref() == Some(updated.as_str()) {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(Error::io("create", folder))?;
    }
    fs::write(file, updated).map_err(Error::io("write", file))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM_THE_LAUNCHER: &str = "<?xml version=\"1.0\"?>\r\n\
        <ModListSaver xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" \
        xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\r\n  \
        <CurrentMode>Expansion1</CurrentMode>\r\n  \
        <ModsDisabled>false</ModsDisabled>\r\n  \
        <EnabledBaseMods />\r\n  \
        <EnabledWOTCMods>\r\n    \
        <string>DLC2COMMUNITYHIGHLANDER</string>\r\n    \
        <string>X2WOTCCOMMUNITYHIGHLANDER</string>\r\n  \
        </EnabledWOTCMods>\r\n\
        </ModListSaver>";

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn written(start: Option<&str>, edition: Edition, mods: &[&str]) -> String {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("ModData_XPAC").join("mod_data.xml");
        if let Some(start) = start {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, start).unwrap();
        }
        write(&file, edition, &names(mods)).unwrap();
        fs::read_to_string(&file).unwrap()
    }

    #[test]
    fn replaces_one_editions_ticks_and_keeps_the_rest() {
        let xml =
            written(Some(FROM_THE_LAUNCHER), Edition::Wotc, &["X2WOTCCommunityHighlander", "WOTC_Colors"]);

        let expected = FROM_THE_LAUNCHER.replace(
            "<string>DLC2COMMUNITYHIGHLANDER</string>\r\n    <string>X2WOTCCOMMUNITYHIGHLANDER</string>",
            "<string>X2WOTCCOMMUNITYHIGHLANDER</string>\r\n    <string>WOTC_COLORS</string>",
        );
        assert_eq!(xml, expected);
    }

    #[test]
    fn the_same_ticks_leave_the_file_untouched() {
        let mods = ["DLC2CommunityHighlander", "X2WOTCCommunityHighlander"];
        assert_eq!(written(Some(FROM_THE_LAUNCHER), Edition::Wotc, &mods), FROM_THE_LAUNCHER);
    }

    #[test]
    fn fills_an_empty_list_and_empties_a_filled_one() {
        let filled = written(Some(FROM_THE_LAUNCHER), Edition::Base, &["Mod"]);
        assert!(
            filled.contains("  <EnabledBaseMods>\r\n    <string>MOD</string>\r\n  </EnabledBaseMods>\r\n")
        );
        assert!(filled.contains("<string>X2WOTCCOMMUNITYHIGHLANDER</string>"));

        let emptied = written(Some(FROM_THE_LAUNCHER), Edition::Wotc, &[]);
        assert!(emptied.contains("  <EnabledBaseMods />\r\n  <EnabledWOTCMods />\r\n</ModListSaver>"));
    }

    #[test]
    fn starts_the_file_when_the_launcher_has_never_run() {
        let xml = written(None, Edition::Wotc, &["Mod"]);

        assert!(xml.starts_with("<?xml version=\"1.0\"?>\r\n<ModListSaver xmlns:xsd="));
        assert!(
            xml.contains(
                "  <CurrentMode>Expansion1</CurrentMode>\r\n  <ModsDisabled>false</ModsDisabled>\r\n"
            )
        );
        assert!(xml.ends_with(
            "  <EnabledWOTCMods>\r\n    <string>MOD</string>\r\n  </EnabledWOTCMods>\r\n</ModListSaver>"
        ));
    }

    #[test]
    fn starts_over_when_the_file_is_not_the_launchers() {
        let xml = written(Some("not xml"), Edition::Base, &["A&B"]);

        assert!(xml.contains("<string>A&amp;B</string>"));
        assert!(!xml.contains("CurrentMode"));
    }
}
