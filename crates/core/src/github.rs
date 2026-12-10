//! The short list of core mods Gatecrasher can fetch from GitHub releases.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::game::Edition;

const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreMod {
    pub dlc_name: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub repo: &'static str,
    pub edition: Edition,
}

pub const CORE_MODS: [CoreMod; 3] = [
    CoreMod {
        dlc_name: "X2WOTCCommunityHighlander",
        name: "Community Highlander",
        summary: "The shared base most War of the Chosen mods build on",
        repo: "X2CommunityCore/X2WOTCCommunityHighlander",
        edition: Edition::Wotc,
    },
    CoreMod {
        dlc_name: "DLC2CommunityHighlander",
        name: "Highlander for Alien Hunters",
        summary: "The part of the Highlander for the Alien Hunters DLC",
        repo: "X2CommunityCore/X2WOTCCommunityHighlander",
        edition: Edition::Wotc,
    },
    CoreMod {
        dlc_name: "X2CommunityHighlander",
        name: "Community Highlander",
        summary: "The shared base many base game mods build on",
        repo: "X2CommunityCore/X2CommunityHighlander",
        edition: Edition::Base,
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    pub published_at: Option<String>,
    pub asset_name: String,
    pub size: u64,
    pub url: String,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    published_at: Option<String>,
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// `v1.32.0` and `CH1.5p1` become `1.32.0` and `1.5p1`.
pub fn version_of(tag: &str) -> String {
    tag.trim_start_matches(|character: char| !character.is_ascii_digit()).to_owned()
}

/// Whether `latest` is a later version than `installed`, comparing the numbers in each.
pub fn is_newer(latest: &str, installed: &str) -> bool {
    let numbers = |version: &str| -> Vec<u64> {
        version
            .split(|character: char| !character.is_ascii_digit())
            .filter_map(|part| part.parse().ok())
            .collect()
    };
    numbers(latest) > numbers(installed)
}

pub fn latest_release(client: &reqwest::blocking::Client, core: &CoreMod) -> Result<Release> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", core.repo);
    let release: ApiRelease = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .and_then(reqwest::blocking::Response::json)
        .map_err(|error| Error::Network(error.to_string()))?;
    pick_asset(core, release).ok_or_else(|| Error::NotFound(format!("A download for {}", core.name)))
}

fn pick_asset(core: &CoreMod, release: ApiRelease) -> Option<Release> {
    let asset = release.assets.into_iter().find(|asset| {
        let name = asset.name.to_ascii_lowercase();
        name.starts_with(&core.dlc_name.to_ascii_lowercase()) && name.ends_with(".zip")
    })?;
    Some(Release {
        version: version_of(&release.tag_name),
        published_at: release.published_at,
        asset_name: asset.name,
        size: asset.size,
        url: asset.browser_download_url,
    })
}

/// Downloads `url` into `file`, reporting bytes received and stopping when `cancelled` is set.
pub fn download(
    client: &reqwest::blocking::Client,
    url: &str,
    file: &Path,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<()> {
    let network = |error: reqwest::Error| Error::Network(error.to_string());
    let mut response = client
        .get(url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(network)?;
    let total = response.content_length();
    let mut out = File::create(file).map_err(Error::io("create", file))?;
    let mut buffer = vec![0u8; 64 * 1024];
    let mut received = 0u64;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            drop(out);
            let _ = std::fs::remove_file(file);
            return Err(Error::Cancelled);
        }
        let read = response.read(&mut buffer).map_err(|error| Error::Network(error.to_string()))?;
        if read == 0 {
            return Ok(());
        }
        out.write_all(&buffer[..read]).map_err(Error::io("write", file))?;
        received += read as u64;
        progress(received, total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_asset_named_after_the_mod() {
        let release = |assets: &[&str]| ApiRelease {
            tag_name: "v1.32.0".into(),
            published_at: None,
            assets: assets
                .iter()
                .map(|name| ApiAsset {
                    name: (*name).into(),
                    size: 1,
                    browser_download_url: format!("https://x/{name}"),
                })
                .collect(),
        };
        let picked = pick_asset(
            &CORE_MODS[0],
            release(&["DLC2CommunityHighlander.zip", "X2WOTCCommunityHighlander.zip"]),
        )
        .unwrap();
        assert_eq!(picked.asset_name, "X2WOTCCommunityHighlander.zip");
        assert_eq!(picked.version, "1.32.0");
        assert_eq!(
            pick_asset(&CORE_MODS[1], release(&["DLC2CommunityHighlander.zip"])).unwrap().asset_name,
            "DLC2CommunityHighlander.zip"
        );
        assert!(pick_asset(&CORE_MODS[2], release(&["notes.txt"])).is_none());
    }

    #[test]
    fn compares_versions_by_their_numbers() {
        assert_eq!(version_of("CH1.5p1"), "1.5p1");
        assert!(is_newer("1.32.0", "1.9.3"));
        assert!(!is_newer("1.32.0", "1.32.0"));
        assert!(!is_newer("1.28.0", "1.32.0"));
        assert!(is_newer("1.5p1", "1.5"));
    }
}
