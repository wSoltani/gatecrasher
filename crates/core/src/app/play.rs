use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, SystemTime};

use serde::Serialize;

use super::{App, Event, GameState};
use crate::crash::{self, Crash};
use crate::error::Result;
use crate::game::Store;
use crate::launch::{self, Shown, Started};
use crate::{epic, library, modlist};

const START_TIMEOUT: Duration = Duration::from_secs(180);
const POLL: Duration = Duration::from_secs(2);

/// Waits for a launch to put the game on screen. The game's own launcher can stay open for as
/// long as the player likes. It starts the game before it closes, so a launcher that is gone
/// with no game running was closed without pressing Play.
struct Start {
    deadline: SystemTime,
    in_launcher: bool,
}

impl Start {
    fn new(started: SystemTime) -> Self {
        Self { deadline: started + START_TIMEOUT, in_launcher: false }
    }

    /// `Some(true)` once the game runs, `Some(false)` once it is clear that it won't.
    fn outcome(&mut self, shown: Shown, now: SystemTime) -> Option<bool> {
        match shown {
            Shown::Game => Some(true),
            Shown::Launcher => {
                self.in_launcher = true;
                None
            }
            Shown::Nothing if self.in_launcher => Some(false),
            Shown::Nothing => (now >= self.deadline).then_some(false),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayState {
    pub running: bool,
    pub crash: Option<Crash>,
}

/// What a launch finds already running. Nothing is started on top of it.
fn already_shown(shown: Shown) -> Option<GameState> {
    match shown {
        Shown::Game => Some(GameState::Running),
        Shown::Launcher => Some(GameState::Starting),
        Shown::Nothing => None,
    }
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
        let by_hand =
            game.store == Store::Epic && game.prefix.is_none() && epic_settings(game.store).is_none();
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
        if let Some(state) = already_shown(launch::shown()) {
            (self.emit)(Event::Game { game_id, state });
            self.watch(game_id, SystemTime::now(), state == GameState::Running);
            return Ok(None);
        }
        let game = {
            let _writing = self.exclusive()?;
            let game = self.settled_game(game_id)?;
            self.update_engine_ini(&game)?;
            self.tick_in_launcher(&game, &modlist::read_enabled(&game)?)?;
            if let Some(settings) = epic_settings(game.store).filter(|_| game.prefix.is_none()) {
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
            let mut start = Start::new(started);
            let seen = already_running
                || loop {
                    thread::sleep(POLL);
                    if let Some(seen) = start.outcome(launch::shown(), SystemTime::now()) {
                        break seen;
                    }
                };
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
        let game = self.settled_game(game_id)?;
        let enabled = modlist::read_enabled(&game)?;
        let mods: Vec<_> = library::scan(&game, &enabled, &self.storage.mod_meta(game.id)?, &self.sizes)
            .into_iter()
            .filter(|found| found.enabled)
            .collect();
        let crash = crash::after(&game, started, &mods);
        let stored = crash.map(|crash| serde_json::to_string(&crash)).transpose()?;
        self.storage.set_crash(game_id, stored.as_deref())?;
        self.fix_after_session(&game)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::app::testing::Bench;
    use crate::game::Edition;

    #[test]
    fn a_start_ends_when_the_games_launcher_is_closed_without_playing() {
        let began = SystemTime::now();
        let after = |seconds| began + Duration::from_secs(seconds);

        let mut start = Start::new(began);
        assert_eq!(start.outcome(Shown::Nothing, after(2)), None);
        assert_eq!(start.outcome(Shown::Launcher, after(4)), None);
        assert_eq!(start.outcome(Shown::Launcher, after(900)), None, "the launcher can stay open");
        assert_eq!(start.outcome(Shown::Nothing, after(902)), Some(false));

        let mut start = Start::new(began);
        assert_eq!(start.outcome(Shown::Launcher, after(2)), None);
        assert_eq!(start.outcome(Shown::Game, after(4)), Some(true));

        let mut start = Start::new(began);
        assert_eq!(start.outcome(Shown::Nothing, after(178)), None);
        assert_eq!(start.outcome(Shown::Nothing, after(180)), Some(false));
    }

    #[test]
    fn a_launch_starts_nothing_on_top_of_a_running_game_or_launcher() {
        assert_eq!(already_shown(Shown::Game), Some(GameState::Running));
        assert_eq!(already_shown(Shown::Launcher), Some(GameState::Starting));
        assert_eq!(already_shown(Shown::Nothing), None);
    }

    #[test]
    fn a_crashed_session_is_remembered_until_dismissed() {
        let bench = Bench::new(Edition::Wotc);
        bench.fake.add_mod("A", "RequiresXPACK=true");
        bench.app.set_enabled(bench.game.id, &[bench.key("A")], true).unwrap();
        let log = bench.game.launch_log();
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        fs::write(&log, "[0001.00] Log: A\n[0002.00] Critical: appError called: Script call stack\n")
            .unwrap();

        bench.app.record_session_end(bench.game.id, SystemTime::now() - Duration::from_secs(5)).unwrap();
        let state = bench.app.play_state(bench.game.id).unwrap();
        assert!(!state.running);
        assert_eq!(state.crash.unwrap().culprit, None);
        assert!(bench.library().crash.is_some());

        bench.app.dismiss_crash(bench.game.id).unwrap();
        assert!(bench.app.play_state(bench.game.id).unwrap().crash.is_none());
    }
}
