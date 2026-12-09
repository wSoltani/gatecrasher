//! Reads `.XComMod` descriptor files, following the rules of the Alternative Mod Launcher.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::text;

pub const DEFAULT_IMAGE: &str = "ModPreview.jpg";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    pub dlc_name: String,
    pub title: String,
    pub description: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub workshop_id: Option<u64>,
    pub requires_xpack: bool,
    pub image: Option<String>,
}

impl ModInfo {
    pub fn parse(dlc_name: &str, contents: &str) -> Self {
        let mut fields: Vec<(String, String)> = Vec::new();
        for line in contents.lines().skip_while(|line| !line.trim_start().starts_with('[')).skip(1) {
            let known = line.split_once('=').and_then(|(key, value)| {
                let key = key.trim().to_ascii_lowercase();
                KEYS.contains(&key.as_str()).then(|| (key, value.to_owned()))
            });
            match (known, fields.last_mut()) {
                (Some(field), _) => fields.push(field),
                (None, Some((_, value))) if !value.is_empty() || !line.trim().is_empty() => {
                    value.push('\n');
                    value.push_str(line);
                }
                _ => {}
            }
        }
        let field = |key: &str| {
            fields
                .iter()
                .rev()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.trim().trim_end_matches('\\').trim())
        };
        let text_field = |key: &str| field(key).filter(|value| !value.is_empty()).map(str::to_owned);

        Self {
            dlc_name: dlc_name.to_owned(),
            title: text_field("title").unwrap_or_else(|| dlc_name.to_owned()),
            description: text_field("description").unwrap_or_default().replace("\\n", "\n"),
            category: text_field("category").filter(|category| !category.eq_ignore_ascii_case("unsorted")),
            tags: field("tags")
                .map(|tags| {
                    tags.split(',').map(str::trim).filter(|tag| !tag.is_empty()).map(str::to_owned).collect()
                })
                .unwrap_or_default(),
            workshop_id: field("publishedfileid").and_then(|id| id.parse().ok()).filter(|id| *id > 0),
            requires_xpack: field("requiresxpack").is_some_and(|value| value.eq_ignore_ascii_case("true")),
            image: text_field("contentimage"),
        }
    }

    pub fn read(folder: &Path) -> Result<Self> {
        let descriptor = find_descriptor(folder)?;
        let dlc_name = descriptor.file_stem().unwrap_or_default().to_string_lossy();
        Ok(Self::parse(&dlc_name, &text::read(&descriptor)?.text))
    }

    /// The preview image inside `folder`, when the file is really there.
    pub fn image_path(&self, folder: &Path) -> Option<PathBuf> {
        [self.image.as_deref(), Some(DEFAULT_IMAGE)]
            .into_iter()
            .flatten()
            .map(|name| folder.join(name))
            .find(|path| path.is_file())
    }
}

const KEYS: [&str; 7] =
    ["publishedfileid", "title", "category", "description", "tags", "contentimage", "requiresxpack"];

pub fn is_descriptor(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("XComMod"))
}

pub fn find_descriptor(folder: &Path) -> Result<PathBuf> {
    fs::read_dir(folder)
        .map_err(Error::io("read", folder))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| is_descriptor(path) && path.is_file())
        .ok_or_else(|| Error::NotFound(format!("A .XComMod file in {}", folder.display())))
}

/// Marks a mod as built for War of the Chosen, keeping every other line of its descriptor.
pub fn set_requires_xpack(folder: &Path, required: bool) -> Result<()> {
    let descriptor = find_descriptor(folder)?;
    let file = text::read(&descriptor)?;
    let newline = if file.text.contains("\r\n") { "\r\n" } else { "\n" };
    let is_flag = |line: &&str| {
        line.split_once('=').is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("RequiresXPACK"))
    };
    let mut lines: Vec<&str> = file.text.lines().filter(|line| !is_flag(line)).collect();
    if required {
        while lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.pop();
        }
        lines.push("RequiresXPACK=true");
    }
    text::write(&descriptor, &(lines.join(newline) + newline), file.encoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_known_fields() {
        let info = ModInfo::parse(
            "X2WOTCCommunityHighlander",
            "[mod]\r\npublishedFileId=1134256495\r\nTitle=X2 WOTC Community Highlander\r\nDescription=Line one\r\n\r\nUsage: a=b\r\nRequiresXPACK=TRUE \r\ntags=Gameplay, UI,\r\ncontentImage=Preview.png\r\n",
        );
        assert_eq!(info.title, "X2 WOTC Community Highlander");
        assert_eq!(info.description, "Line one\n\nUsage: a=b");
        assert_eq!(info.workshop_id, Some(1_134_256_495));
        assert!(info.requires_xpack);
        assert_eq!(info.tags, ["Gameplay", "UI"]);
        assert_eq!(info.image.as_deref(), Some("Preview.png"));
        assert_eq!(info.category, None);
    }

    #[test]
    fn falls_back_to_the_dlc_name_and_takes_the_last_duplicate() {
        let info = ModInfo::parse(
            "Plain",
            "[mod]\npublishedFileId=0\nTitle=\nCategory=Voice\nCategory=Unsorted\ncategory=Maps\n",
        );
        assert_eq!(info.title, "Plain");
        assert_eq!(info.workshop_id, None);
        assert!(!info.requires_xpack);
        assert_eq!(info.category.as_deref(), Some("Maps"));
    }

    #[test]
    fn adds_and_removes_the_wotc_flag_without_touching_other_lines() {
        let folder = tempfile::tempdir().unwrap();
        let descriptor = folder.path().join("Squad.XComMod");
        fs::write(&descriptor, "[mod]\r\nTitle=Squad\r\nrequiresxpack=false\r\n\r\n").unwrap();

        set_requires_xpack(folder.path(), true).unwrap();
        assert_eq!(
            fs::read_to_string(&descriptor).unwrap(),
            "[mod]\r\nTitle=Squad\r\nRequiresXPACK=true\r\n"
        );
        assert!(ModInfo::read(folder.path()).unwrap().requires_xpack);

        set_requires_xpack(folder.path(), false).unwrap();
        assert_eq!(fs::read_to_string(&descriptor).unwrap(), "[mod]\r\nTitle=Squad\r\n");
    }
}
