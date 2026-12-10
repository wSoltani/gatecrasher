//! Sending the usage report, and showing the person what it holds.

use super::App;
use crate::error::Result;
use crate::library;
use crate::storage::UsageState;
use crate::usage::{self, Due, GameReport, Message, Report};

impl App {
    /// What a usage report holds right now, whether or not one is due.
    pub fn usage_report(&self) -> Result<Report> {
        self.report_of(&self.usage_state()?)
    }

    /// Sends what is due: at most one report a day, or one last message after reports are turned off.
    pub fn report_usage(&self) -> Result<()> {
        let _reporting = self.reporting.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut state = self.usage_state()?;
        let today = usage::today();
        match usage::due(&self.storage.settings()?, &state, today) {
            Due::Nothing => return Ok(()),
            Due::Report => {
                self.send_usage(&Message::Report(self.report_of(&state)?))?;
                log::info!("usage report sent");
                state.reported_on = Some(today);
                state.turned_off_sent = false;
            }
            Due::TurnedOff => {
                let reported = state.reported_on.map(|_| state.install_id.clone());
                self.send_usage(&Message::turned_off(reported))?;
                log::info!("usage data is off; said so once");
                state.reported_on = None;
                state.turned_off_sent = true;
            }
        }
        self.storage.save_usage(&state)
    }

    /// The stored state, with this install's ID made if it has none yet.
    pub(super) fn usage_state(&self) -> Result<UsageState> {
        let mut state = self.storage.usage()?;
        if state.install_id.is_empty() {
            state.install_id = usage::new_id()?;
            self.storage.save_usage(&state)?;
        }
        Ok(state)
    }

    fn report_of(&self, state: &UsageState) -> Result<Report> {
        let games = self.storage.games()?;
        Ok(Report {
            install_id: state.install_id.clone(),
            app_version: env!("CARGO_PKG_VERSION"),
            games: games
                .iter()
                .map(|game| GameReport {
                    store: game.store,
                    edition: game.edition,
                    mods: usage::mods_range(library::mod_folders(&game.mod_roots).len()),
                })
                .collect(),
        })
    }

    fn send_usage(&self, message: &Message) -> Result<()> {
        match &self.send_usage {
            Some(send) => send(message),
            None => usage::post(self.http()?, message),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::app::testing::Bench;
    use crate::game::{Edition, Store};
    use crate::storage::Settings;

    fn bench(send: bool) -> Bench {
        let bench = Bench::epic(Edition::Wotc);
        let settings = Settings {
            setup_done: true,
            usage_data_shown: true,
            send_usage_data: send,
            ..Settings::default()
        };
        bench.app.save_settings(&settings).unwrap();
        bench
    }

    fn turn(bench: &Bench, on: bool) {
        let settings = Settings { send_usage_data: on, ..bench.app.settings().unwrap() };
        bench.app.save_settings(&settings).unwrap();
    }

    fn sent(bench: &Bench) -> Vec<Message> {
        bench.sent.lock().unwrap().clone()
    }

    #[test]
    fn one_report_a_day_names_the_install_the_version_and_each_game() {
        let bench = bench(true);
        for name in ["A", "B", "C"] {
            bench.fake.add_mod(name, "");
        }

        bench.app.report_usage().unwrap();
        bench.app.report_usage().unwrap();

        let id = bench.app.storage.usage().unwrap().install_id;
        assert_eq!(id.len(), 32);
        assert_eq!(
            sent(&bench),
            [Message::Report(Report {
                install_id: id,
                app_version: env!("CARGO_PKG_VERSION"),
                games: vec![GameReport { store: Store::Epic, edition: Edition::Wotc, mods: "1-9" }],
            })]
        );
    }

    #[test]
    fn nothing_is_sent_before_the_person_has_seen_what_is_sent() {
        let bench = Bench::epic(Edition::Wotc);
        bench.app.save_settings(&Settings { setup_done: true, ..Settings::default() }).unwrap();

        bench.app.report_usage().unwrap();

        assert_eq!(sent(&bench), []);
    }

    #[test]
    fn a_report_that_did_not_arrive_is_sent_at_the_next_try() {
        let bench = bench(true);
        bench.offline.store(true, Ordering::Relaxed);
        assert!(bench.app.report_usage().is_err());

        bench.offline.store(false, Ordering::Relaxed);
        bench.app.report_usage().unwrap();

        assert_eq!(sent(&bench).len(), 1);
    }

    #[test]
    fn turning_it_off_sends_one_last_message_and_then_nothing() {
        let bench = bench(true);
        bench.app.report_usage().unwrap();
        let id = bench.app.storage.usage().unwrap().install_id;

        turn(&bench, false);
        bench.app.report_usage().unwrap();
        bench.app.report_usage().unwrap();

        assert_eq!(sent(&bench)[1..], [Message::turned_off(Some(id.clone()))]);

        turn(&bench, true);
        bench.app.report_usage().unwrap();
        assert!(matches!(&sent(&bench)[2], Message::Report(report) if report.install_id == id));
    }

    #[test]
    fn turning_it_off_before_any_report_names_no_install() {
        let bench = bench(false);

        bench.app.report_usage().unwrap();
        bench.app.report_usage().unwrap();

        assert_eq!(sent(&bench), [Message::turned_off(None)]);
    }

    #[test]
    fn the_report_shown_to_the_person_is_the_one_that_is_sent() {
        let bench = bench(true);
        let shown = bench.app.usage_report().unwrap();

        bench.app.report_usage().unwrap();

        assert_eq!(sent(&bench), [Message::Report(shown)]);
    }
}
