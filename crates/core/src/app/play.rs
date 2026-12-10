use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, SystemTime};

use serde::Serialize;

use super::{App, Event, GameState};
use crate::error::Result;
use crate::game::Store;
use crate::launch::{self, Crash, Started};
use crate::{epic, modlist};

const START_TIMEOUT: Duration = Duration::from_secs(180);
const POLL: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayState {
    pub running: bool,
    pub crash: Option<Crash>,
}

/// Epic's settings file when it is the way arguments reach this store's build.
fn epic_settings(store: Store) -> Option<std::path::PathBuf> {
    epic::settings_file().filter(|file| store == Store::Epic && file.is_file())
}

impl App {
    /// The launch options as a line the user has to paste into Epic. `None` when Gatecrasher
    /// passes them itself; an Epic launcher from before the current one keeps its settings
    /// somewhere Gatecrasher doesn't know.
    pub fn launch_line_to_paste(&self, game_id: i64) -> Result<Option<String>> {
        let game = self.storage.game(game_id)?;
        let by_hand = game.store == Store::Epic && epic_settings(game.store).is_none();
        Ok(by_hand.then(|| launch::epic_arguments(&game.launch_options)))
    }

    /// Whether the game is running now. If it is, Gatecrasher waits for it to close.
    pub fn play_state(self: &Arc<Self>, game_id: i64) -> Result<PlayState> {
        let running = launch::is_running();
        if running {
            self.watch(game_id, SystemTime::now(), true);
        }
        let crash = self.storage.crash(game_id)?.and_then(|crash| serde_json::from_str(&crash).ok());
        Ok(PlayState { running, crash })
    }

    /// Starts the game. Returns a link when the store's launcher has to open it.
    pub fn launch(self: &Arc<Self>, game_id: i64) -> Result<Option<String>> {
        let game = {
            let _writing = self.exclusive()?;
            let game = self.storage.game(game_id)?;
            self.update_engine_ini(&game)?;
            if let Some(settings) = epic_settings(game.store) {
                epic::set_launch_arguments(&settings, &launch::epic_arguments(&game.launch_options))?;
            }
            self.storage.set_crash(game_id, None)?;
            game
        };
        let started = launch::start(&game)?;
        (self.emit)(Event::Game { game_id, state: GameState::Starting });
        self.watch(game_id, SystemTime::now(), false);
        Ok(match started {
            Started::Process => None,
            Started::Link(link) => Some(link),
        })
    }

    pub fn dismiss_crash(&self, game_id: i64) -> Result<()> {
        self.storage.set_crash(game_id, None)
    }

    /// Follows one game session on a background thread: waits for the process, then for its end.
    fn watch(self: &Arc<Self>, game_id: i64, started: SystemTime, already_running: bool) {
        if self.watching.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = Arc::clone(self);
        thread::spawn(move || {
            let mut seen = already_running;
            let deadline = started + START_TIMEOUT;
            while !seen && SystemTime::now() < deadline {
                thread::sleep(POLL);
                seen = launch::is_running();
            }
            if seen {
                (app.emit)(Event::Game { game_id, state: GameState::Running });
                while launch::is_running() {
                    thread::sleep(POLL);
                }
                if let Err(error) = app.record_session_end(game_id, started) {
                    log::warn!("could not read the last session's log: {error}");
                }
            }
            app.watching.store(false, Ordering::SeqCst);
            (app.emit)(Event::Game { game_id, state: GameState::Stopped });
        });
    }

    fn record_session_end(&self, game_id: i64, started: SystemTime) -> Result<()> {
        let game = self.storage.game(game_id)?;
        let crash = launch::crash_after(&game, started, &modlist::read_enabled(&game)?);
        let stored = crash.map(|crash| serde_json::to_string(&crash)).transpose()?;
        self.storage.set_crash(game_id, stored.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::app::testing::Bench;
    use crate::game::Edition;

    #[test]
    fn a_crashed_session_is_remembered_until_dismissed() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "RequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap();
        let log = bench.game.launch_log();
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        fs::write(&log, "Log: A\nCritical: appError called\n").unwrap();

        bench.app.record_session_end(bench.game.id, SystemTime::now() - Duration::from_secs(5)).unwrap();
        let state = bench.app.play_state(bench.game.id).unwrap();
        assert!(!state.running);
        assert_eq!(state.crash.unwrap().last_mod.as_deref(), Some("A"));
        assert!(bench.library().crash.is_some());

        bench.app.dismiss_crash(bench.game.id).unwrap();
        assert!(bench.app.play_state(bench.game.id).unwrap().crash.is_none());
    }
}
