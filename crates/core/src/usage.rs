//! The usage report: a random install ID, the app version, and each game's store, edition and
//! a range for its number of mods. Nothing else leaves the PC through this module.

use serde::Serialize;

use crate::error::{Error, Result};
use crate::game::{Edition, Store};
use crate::storage::{Settings, UsageState, now};

/// Where reports go. A build can name its own server with `GATECRASHER_USAGE_ENDPOINT`.
/// Debug builds send nothing unless they name one, so test runs never count as installs.
pub const ENDPOINT: Option<&str> = match option_env!("GATECRASHER_USAGE_ENDPOINT") {
    Some(endpoint) => Some(endpoint),
    None if cfg!(debug_assertions) => None,
    None => Some("https://gatecrasher.wsoltani.com/usage"),
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Message {
    Report(Report),
    #[serde(rename_all = "camelCase")]
    TurnedOff {
        /// Only when the server has a record to delete.
        #[serde(skip_serializing_if = "Option::is_none")]
        install_id: Option<String>,
        turned_off: bool,
    },
}

impl Message {
    pub fn turned_off(install_id: Option<String>) -> Self {
        Self::TurnedOff { install_id, turned_off: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub install_id: String,
    pub app_version: &'static str,
    pub games: Vec<GameReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameReport {
    pub store: Store,
    pub edition: Edition,
    pub mods: &'static str,
}

/// Sends one message; the app passes its own so tests never reach the network.
pub type Sender = Box<dyn Fn(&Message) -> Result<()> + Send + Sync>;

pub fn post(client: &reqwest::blocking::Client, message: &Message) -> Result<()> {
    let Some(endpoint) = ENDPOINT else {
        log::info!("debug build without a usage server; nothing sent");
        return Ok(());
    };
    client
        .post(endpoint)
        .json(message)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map(drop)
        .map_err(|error| Error::Network(error.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    Nothing,
    Report,
    TurnedOff,
}

/// What to send now: nothing until the person has seen what is sent, then one report a day,
/// or one last message after they turn it off.
pub fn due(settings: &Settings, state: &UsageState, today: i64) -> Due {
    if !settings.setup_done || !settings.usage_data_shown {
        Due::Nothing
    } else if settings.send_usage_data {
        if state.reported_on == Some(today) { Due::Nothing } else { Due::Report }
    } else if state.turned_off_sent {
        Due::Nothing
    } else {
        Due::TurnedOff
    }
}

/// The current day, counted from 1970 in UTC.
pub fn today() -> i64 {
    now().div_euclid(24 * 60 * 60)
}

pub fn new_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| Error::Invalid(format!("no random numbers: {error}")))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The range a number of mods falls in, so the exact number stays on the PC.
pub fn mods_range(count: usize) -> &'static str {
    match count {
        0 => "0",
        1..=9 => "1-9",
        10..=19 => "10-19",
        20..=49 => "20-49",
        50..=99 => "50-99",
        100..=199 => "100-199",
        200..=399 => "200-399",
        _ => "400+",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn settings(setup_done: bool, shown: bool, send: bool) -> Settings {
        Settings { setup_done, usage_data_shown: shown, send_usage_data: send, ..Settings::default() }
    }

    #[test]
    fn nothing_is_due_before_the_person_has_seen_what_is_sent() {
        let state = UsageState::default();
        assert_eq!(due(&settings(false, true, true), &state, 7), Due::Nothing);
        assert_eq!(due(&settings(true, false, true), &state, 7), Due::Nothing);
        assert_eq!(due(&settings(true, false, false), &state, 7), Due::Nothing);
    }

    #[test]
    fn a_report_is_due_once_a_day() {
        let on = settings(true, true, true);
        let mut state = UsageState::default();
        assert_eq!(due(&on, &state, 7), Due::Report);
        state.reported_on = Some(7);
        assert_eq!(due(&on, &state, 7), Due::Nothing);
        assert_eq!(due(&on, &state, 8), Due::Report);
    }

    #[test]
    fn turning_it_off_is_said_once() {
        let off = settings(true, true, false);
        let mut state = UsageState::default();
        assert_eq!(due(&off, &state, 7), Due::TurnedOff);
        state.turned_off_sent = true;
        assert_eq!(due(&off, &state, 9), Due::Nothing);
    }

    #[test]
    fn a_report_holds_exactly_the_four_things() {
        let report = Message::Report(Report {
            install_id: "0f".repeat(16),
            app_version: "1.0.0",
            games: vec![GameReport { store: Store::Epic, edition: Edition::Wotc, mods: mods_range(23) }],
        });
        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            json!({
                "installId": "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f",
                "appVersion": "1.0.0",
                "games": [{ "store": "epic", "edition": "wotc", "mods": "20-49" }],
            })
        );
    }

    #[test]
    fn the_last_message_names_the_install_only_when_one_was_reported() {
        assert_eq!(
            serde_json::to_value(Message::turned_off(Some("ab".into()))).unwrap(),
            json!({ "installId": "ab", "turnedOff": true })
        );
        assert_eq!(serde_json::to_value(Message::turned_off(None)).unwrap(), json!({ "turnedOff": true }));
    }

    #[test]
    fn mod_counts_become_ranges() {
        let ranges = [0, 1, 9, 10, 19, 20, 49, 50, 99, 100, 199, 200, 399, 400, 5000].map(mods_range);
        assert_eq!(
            ranges,
            [
                "0", "1-9", "1-9", "10-19", "10-19", "20-49", "20-49", "50-99", "50-99", "100-199",
                "100-199", "200-399", "200-399", "400+", "400+"
            ]
        );
    }

    #[test]
    fn an_install_id_is_32_hex_digits_and_new_each_time() {
        let (first, second) = (new_id().unwrap(), new_id().unwrap());
        assert_eq!(first.len(), 32);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }
}
