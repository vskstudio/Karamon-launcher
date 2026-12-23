use std::fmt;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::shared::locked::locked;

const HIDE_DELAY: Duration = Duration::from_secs(2);

/// The launcher window, as seen while a game runs.
pub trait KeepAliveWindow: Send + Sync {
    /// Hides the window without closing it.
    fn hide(&self);
    /// Shows the window again, or opens a new one.
    fn reveal(&self);
    /// Closes the window.
    fn close(&self);
    /// Ends the launcher.
    fn quit(&self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Hiding {
    #[default]
    No,
    Pending(u64),
    Hidden,
}

#[derive(Debug, Default)]
struct State {
    game_running: bool,
    hiding: Hiding,
    closed_during_game: bool,
    launches: u64,
}

/// Decides when the launcher hides, comes back or quits around a game.
pub struct GameKeepAlive {
    window: Box<dyn KeepAliveWindow>,
    quits_with_last_window: bool,
    delay: Duration,
    state: Mutex<State>,
}

impl fmt::Debug for GameKeepAlive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GameKeepAlive")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl GameKeepAlive {
    /// Acts on `window`.
    ///
    /// `quits_with_last_window` is false on macOS, where an application outlives its
    /// windows.
    pub fn new(window: Box<dyn KeepAliveWindow>, quits_with_last_window: bool) -> Self {
        Self {
            window,
            quits_with_last_window,
            delay: HIDE_DELAY,
            state: Mutex::default(),
        }
    }

    pub(crate) fn game_started(self: &Arc<Self>, close_launcher: bool) {
        let mut state = locked(&self.state);
        state.game_running = true;
        if !close_launcher || state.hiding != Hiding::No {
            return;
        }
        state.launches = state.launches.saturating_add(1);
        let pending = Hiding::Pending(state.launches);
        state.hiding = pending;
        drop(state);
        let keep_alive = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(keep_alive.delay);
            keep_alive.hide_if(pending);
        });
    }

    pub(crate) fn last_game_exited(&self, crashed: bool) {
        let mut state = locked(&self.state);
        state.game_running = false;
        let hidden = state.hiding == Hiding::Hidden;
        let closed = state.closed_during_game;
        state.hiding = Hiding::No;
        state.closed_during_game = false;
        drop(state);
        if crashed && (hidden || closed) {
            self.window.reveal();
        } else if hidden {
            self.window.close();
        } else if closed && self.quits_with_last_window {
            self.window.quit();
        }
    }

    /// The player closed the last window: the launcher stays while a game runs.
    pub fn all_windows_closed(&self) {
        let mut state = locked(&self.state);
        if state.game_running {
            state.closed_during_game = true;
            return;
        }
        drop(state);
        if self.quits_with_last_window {
            self.window.quit();
        }
    }

    /// The player asked for the window again.
    pub fn window_requested(&self) {
        let mut state = locked(&self.state);
        if state.hiding == Hiding::Hidden {
            state.hiding = Hiding::No;
        }
        state.closed_during_game = false;
        drop(state);
        self.window.reveal();
    }

    fn hide_if(&self, pending: Hiding) {
        let mut state = locked(&self.state);
        if state.hiding != pending {
            return;
        }
        state.hiding = Hiding::Hidden;
        drop(state);
        self.window.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Seen(Arc<Mutex<Vec<&'static str>>>);

    impl KeepAliveWindow for Seen {
        fn hide(&self) {
            locked(&self.0).push("hide");
        }
        fn reveal(&self) {
            locked(&self.0).push("reveal");
        }
        fn close(&self) {
            locked(&self.0).push("close");
        }
        fn quit(&self) {
            locked(&self.0).push("quit");
        }
    }

    fn started(close_launcher: bool) -> (Seen, Arc<GameKeepAlive>) {
        let seen = Seen::default();
        let mut keep_alive = GameKeepAlive::new(Box::new(seen.clone()), true);
        keep_alive.delay = Duration::from_hours(1);
        let keep_alive = Arc::new(keep_alive);
        keep_alive.game_started(close_launcher);
        (seen, keep_alive)
    }

    #[test]
    fn a_hidden_launcher_closes_after_the_game_and_returns_after_a_crash() {
        for (crashed, expected) in [(false, ["hide", "close"]), (true, ["hide", "reveal"])] {
            let (seen, keep_alive) = started(true);
            keep_alive.hide_if(Hiding::Pending(1));
            keep_alive.last_game_exited(crashed);
            assert_eq!(*locked(&seen.0), expected);
        }
    }

    #[test]
    fn a_game_that_ends_before_the_delay_never_hides_the_launcher() {
        let (seen, keep_alive) = started(true);
        keep_alive.last_game_exited(false);
        keep_alive.hide_if(Hiding::Pending(1));
        assert!(locked(&seen.0).is_empty());
    }

    #[test]
    fn a_launcher_closed_during_the_game_quits_with_it() {
        let (seen, keep_alive) = started(false);
        keep_alive.all_windows_closed();
        assert!(locked(&seen.0).is_empty());
        keep_alive.last_game_exited(false);
        assert_eq!(*locked(&seen.0), ["quit"]);
    }
}
