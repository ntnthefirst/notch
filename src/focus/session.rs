//! A focus session: a length of time to work undisturbed.
//!
//! While it lasts, notifications are held back and a distracting app that
//! stays in front earns a gentle nudge. A pause stops the count and the
//! nudges, but not the holding: a break is still part of the session. At
//! the end the held notifications come back in order, with a summary.

use super::countdown::{Countdown, Phase};
use super::held::{Held, HeldNotification};
use super::nudge::{Nudge, NudgeRules, Nudger};
use crate::strings::Text;
use crate::theme::focus as tuning;

#[cfg(test)]
mod tests;

/// A focus session that is going on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    countdown: Countdown,
    pauses: u32,
    /// Time spent in pauses that have ended.
    paused_ms: u64,
    /// When the current pause began.
    paused_since_ms: Option<u64>,
    held: Held,
    nudger: Nudger,
}

impl Session {
    /// Starts a session at `now_ms`. A length outside the allowed range is
    /// brought inside it.
    pub fn start(length_ms: u64, rules: NudgeRules, now_ms: u64) -> Self {
        let length_ms = length_ms.clamp(tuning::SESSION_MIN_MS, tuning::SESSION_MAX_MS);
        Self {
            countdown: Countdown::start(length_ms, now_ms),
            pauses: 0,
            paused_ms: 0,
            paused_since_ms: None,
            held: Held::default(),
            nudger: Nudger::new(rules),
        }
    }

    /// The planned length, with every extension.
    pub const fn length_ms(&self) -> u64 {
        self.countdown.length_ms()
    }

    pub fn phase(&self, now_ms: u64) -> Phase {
        self.countdown.phase(now_ms)
    }

    /// How far along the session is, from 0 to 1, for the progress ring.
    pub fn progress(&self, now_ms: u64) -> f32 {
        self.countdown.progress(now_ms)
    }

    pub fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.countdown.remaining_ms(now_ms)
    }

    /// When the session will be done if it keeps running. `None` while
    /// paused. The host waits for this moment and then calls
    /// [`Session::finish`].
    pub fn ends_at_ms(&self) -> Option<u64> {
        self.countdown.ends_at_ms()
    }

    /// Takes a break. Returns whether anything changed.
    pub fn pause(&mut self, now_ms: u64) -> bool {
        if !self.countdown.pause(now_ms) {
            return false;
        }
        self.pauses = self.pauses.saturating_add(1);
        self.paused_since_ms = Some(now_ms);
        self.nudger.look_away();
        true
    }

    /// Ends the break. Returns whether anything changed.
    pub fn resume(&mut self, now_ms: u64) -> bool {
        if !self.countdown.resume(now_ms) {
            return false;
        }
        self.paused_ms = self.paused_ms.saturating_add(self.current_pause_ms(now_ms));
        self.paused_since_ms = None;
        true
    }

    /// Makes the session longer, up to the longest one allowed.
    pub fn extend(&mut self, extra_ms: u64, now_ms: u64) {
        let room = tuning::SESSION_MAX_MS.saturating_sub(self.countdown.length_ms());
        self.countdown.extend(extra_ms.min(room), now_ms);
    }

    /// Holds back a notification from the app `process`, known to the host
    /// by `id`.
    pub fn hold(&mut self, process: &str, id: u64) {
        self.held.hold(process, id);
    }

    /// What is being held, for a count on the focus page.
    pub const fn held(&self) -> &Held {
        &self.held
    }

    /// Tells which app is in front at `now_ms`; `None` when no window is.
    /// Returns a nudge when one is due. Call it when another window comes
    /// in front, and again at [`Session::next_nudge_at_ms`].
    pub fn foreground(&mut self, process: Option<&str>, now_ms: u64) -> Option<Nudge> {
        if self.countdown.phase(now_ms) != Phase::Running {
            self.nudger.look_away();
            return None;
        }
        self.nudger.observe(process, now_ms)
    }

    /// When the next nudge is due if nothing changes. `None` while paused
    /// or while no distracting app is in front.
    pub fn next_nudge_at_ms(&self) -> Option<u64> {
        if self.paused_since_ms.is_some() {
            return None;
        }
        self.nudger.due_at_ms()
    }

    /// Ends the session, whether its time is up or the user had enough.
    pub fn finish(self, now_ms: u64) -> Ended {
        let summary = Summary {
            planned_ms: self.countdown.length_ms(),
            focused_ms: self.countdown.elapsed_ms(now_ms),
            completed: self.countdown.phase(now_ms) == Phase::Done,
            pauses: self.pauses,
            paused_ms: self.paused_ms.saturating_add(self.current_pause_ms(now_ms)),
            held: self.held.total(),
            held_by_app: self.held.by_app().to_vec(),
            nudges: self.nudger.count(),
        };
        Ended {
            summary,
            released: self.held.release(),
        }
    }

    /// Drops the session without a summary. The held notifications still
    /// come back, oldest first.
    pub fn cancel(self) -> Vec<HeldNotification> {
        self.held.release()
    }

    fn current_pause_ms(&self, now_ms: u64) -> u64 {
        self.paused_since_ms
            .map_or(0, |since| now_ms.saturating_sub(since))
    }
}

/// What a finished session leaves behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    pub summary: Summary,
    /// The notifications that were held back, oldest first.
    pub released: Vec<HeldNotification>,
}

/// How a focus session went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub planned_ms: u64,
    /// Time spent focused, without the pauses.
    pub focused_ms: u64,
    /// Whether the planned time was reached.
    pub completed: bool,
    pub pauses: u32,
    pub paused_ms: u64,
    /// How many notifications were held back.
    pub held: u32,
    /// The same per app, in order of each app's first notification.
    pub held_by_app: Vec<(String, u32)>,
    pub nudges: u32,
}

/// One line of the summary: a label and a number to show beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stat {
    pub label: Text,
    pub value: StatValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatValue {
    /// A length of time in milliseconds.
    Duration(u64),
    Count(u32),
}

impl Summary {
    /// The summary as the lines the focus page shows, in order.
    pub const fn stats(&self) -> [Stat; 4] {
        [
            Stat {
                label: Text::FocusFocused,
                value: StatValue::Duration(self.focused_ms),
            },
            Stat {
                label: Text::FocusPauses,
                value: StatValue::Count(self.pauses),
            },
            Stat {
                label: Text::FocusHeld,
                value: StatValue::Count(self.held),
            },
            Stat {
                label: Text::FocusNudges,
                value: StatValue::Count(self.nudges),
            },
        ]
    }
}
