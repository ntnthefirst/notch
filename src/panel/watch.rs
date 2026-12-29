//! When to look where the cursor is.
//!
//! Reading the position of the cursor is cheap but not free, and most of
//! the time the mouse lies still. So the position is read on a slow timer
//! only while the mouse is in use. Once the cursor has not moved for a
//! while the timer stops, and the panel asks Windows for the next report
//! of the mouse instead. That one report starts the timer again. With the
//! mouse at rest nothing runs at all.

use crate::platform::px::PxPoint;
use crate::theme::panel::CURSOR_IDLE_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Not watching: the panel is put away and the cursor cannot bring it
    /// back.
    Off,
    /// The cursor is at rest. Waiting for the mouse to report something.
    Asleep,
    /// The mouse is in use. Reading the cursor on a timer.
    Awake,
}

/// Decides between reading the cursor on a timer and waiting for the mouse.
#[derive(Debug)]
pub struct Watcher {
    state: State,
    last: Option<PxPoint>,
    moved_at: u64,
}

impl Default for Watcher {
    fn default() -> Self {
        Self {
            state: State::Off,
            last: None,
            moved_at: 0,
        }
    }
}

impl Watcher {
    /// Whether the timer that reads the cursor has to run.
    pub fn polls(&self) -> bool {
        self.state == State::Awake
    }

    /// Whether Windows has to report the mouse, to end the rest.
    pub fn waits_for_mouse(&self) -> bool {
        self.state == State::Asleep
    }

    /// Starts or stops watching, at `now` in milliseconds. Starting counts
    /// as the mouse having moved: the first look follows at once.
    pub fn enable(&mut self, enabled: bool, now: u64) {
        match (enabled, self.state) {
            (true, State::Off) => self.wake(now),
            (false, _) => self.state = State::Off,
            (true, _) => {}
        }
    }

    /// The mouse reported something. Returns whether that ended a rest, in
    /// which case the cursor is worth a look right away.
    pub fn stirred(&mut self, now: u64) -> bool {
        let slept = self.state == State::Asleep;
        if slept {
            self.wake(now);
        }
        slept
    }

    /// The cursor was read. `None` is Windows not telling, which counts as
    /// the cursor not having moved.
    pub fn looked(&mut self, cursor: Option<PxPoint>, now: u64) {
        if self.state != State::Awake {
            return;
        }
        if cursor.is_some() && cursor != self.last {
            self.last = cursor;
            self.moved_at = now;
        } else if now.saturating_sub(self.moved_at) >= u64::from(CURSOR_IDLE_MS) {
            self.state = State::Asleep;
        }
    }

    fn wake(&mut self, now: u64) {
        self.state = State::Awake;
        self.moved_at = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDLE: u64 = CURSOR_IDLE_MS as u64;

    fn awake() -> Watcher {
        let mut watcher = Watcher::default();
        watcher.enable(true, 0);
        watcher
    }

    #[test]
    fn nothing_runs_until_watching_starts() {
        let watcher = Watcher::default();
        assert!(!watcher.polls());
        assert!(!watcher.waits_for_mouse());
    }

    #[test]
    fn a_moving_cursor_keeps_the_timer_running() {
        let mut watcher = awake();
        for step in 0..200 {
            watcher.looked(Some(PxPoint::new(step, 0)), step as u64 * 40);
            assert!(watcher.polls());
        }
    }

    #[test]
    fn a_cursor_at_rest_stops_the_timer_and_waits_for_the_mouse() {
        let mut watcher = awake();
        let rest = Some(PxPoint::new(5, 5));
        watcher.looked(rest, 100);
        watcher.looked(rest, 100 + IDLE - 1);
        assert!(watcher.polls());
        watcher.looked(rest, 100 + IDLE);
        assert!(!watcher.polls());
        assert!(watcher.waits_for_mouse());
    }

    #[test]
    fn the_mouse_ends_the_rest_once() {
        let mut watcher = awake();
        watcher.looked(None, IDLE);
        assert!(watcher.waits_for_mouse());
        assert!(watcher.stirred(IDLE + 500));
        assert!(watcher.polls());
        assert!(!watcher.stirred(IDLE + 501));
        // The rest is counted anew from the moment the mouse stirred.
        watcher.looked(None, IDLE + 500 + IDLE - 1);
        assert!(watcher.polls());
        watcher.looked(None, IDLE + 500 + IDLE);
        assert!(watcher.waits_for_mouse());
    }

    #[test]
    fn a_cursor_windows_will_not_report_counts_as_resting() {
        let mut watcher = awake();
        watcher.looked(Some(PxPoint::new(1, 1)), 10);
        watcher.looked(None, 10 + IDLE);
        assert!(watcher.waits_for_mouse());
    }

    #[test]
    fn switched_off_it_ignores_the_mouse() {
        let mut watcher = awake();
        watcher.enable(false, 10);
        assert!(!watcher.polls() && !watcher.waits_for_mouse());
        assert!(!watcher.stirred(20));
        watcher.looked(Some(PxPoint::new(1, 1)), 30);
        assert!(!watcher.polls() && !watcher.waits_for_mouse());
        watcher.enable(true, 40);
        assert!(watcher.polls());
    }

    #[test]
    fn enabling_twice_does_not_restart_the_count() {
        let mut watcher = awake();
        watcher.enable(true, IDLE - 1);
        watcher.looked(None, IDLE);
        assert!(watcher.waits_for_mouse());
        // Asleep is still enabled.
        watcher.enable(true, IDLE + 1);
        assert!(watcher.waits_for_mouse());
    }
}
