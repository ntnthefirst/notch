//! The media state the panel shows: every session that plays something,
//! which of them is the current one, and where each is on its timeline.
//!
//! The model never reads a clock and never talks to Windows. The host
//! passes in what the sessions report as [`Update`]s, each with the time
//! it arrived, and asks for positions with the time of the frame it draws.

use std::cmp::Reverse;

use super::report::{SessionId, Snapshot, Update};

mod scrub;
#[cfg(test)]
mod scrub_tests;
mod session;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod track_tests;

pub use scrub::Scrub;
pub use session::Session;

/// What an [`Update`] did, so the host draws and animates only when there
/// is a reason to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// Something the panel shows is different now.
    pub changed: bool,
    /// The session of the update moved on to another piece.
    pub track_changed: bool,
    /// Another session is the current one now.
    pub current_changed: bool,
}

impl Change {
    const NONE: Self = Self {
        changed: false,
        track_changed: false,
        current_changed: false,
    };
    const CHANGED: Self = Self {
        changed: true,
        ..Self::NONE
    };

    const fn or(self, other: Self) -> Self {
        Self {
            changed: self.changed || other.changed,
            track_changed: self.track_changed || other.track_changed,
            current_changed: self.current_changed || other.current_changed,
        }
    }
}

/// Every session, and which one the panel shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Media {
    sessions: Vec<Session>,
    chosen: Option<SessionId>,
    system_current: Option<SessionId>,
    scrub: Option<Scrub>,
}

impl Media {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes in what a session reported at `now_ms`.
    pub fn apply(&mut self, update: Update, now_ms: u64) -> Change {
        let before = self.current().map(Session::id);
        let subject = update.session();
        let mut change = match update {
            Update::Added(snapshot) => self.add(*snapshot, now_ms),
            Update::Removed(id) => self.remove(id),
            Update::Track { id, track } => self.on_session(id, |s| s.set_track(track, now_ms)),
            Update::Playback { id, playback } => {
                self.on_session(id, |s| s.set_playback(playback, now_ms))
            }
            Update::Timeline { id, timeline } => {
                self.on_session(id, |s| s.set_timeline(timeline, now_ms))
            }
            Update::SystemCurrent(id) => {
                self.system_current = id;
                Change::NONE
            }
        };
        if self.check_scrub(subject, change.track_changed) {
            change.changed = true;
        }
        change.current_changed = self.current().map(Session::id) != before;
        change.changed |= change.current_changed;
        change
    }

    /// Every session, in the order they appeared.
    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }

    pub fn session(&self, id: SessionId) -> Option<&Session> {
        self.sessions.iter().find(|session| session.id == id)
    }

    /// The session the panel shows. The user's own choice stays for as
    /// long as that session exists. Otherwise a session that plays beats
    /// one that does not, and between equals the one that last started,
    /// stopped or changed track wins.
    pub fn current(&self) -> Option<&Session> {
        if let Some(chosen) = self.chosen.and_then(|id| self.session(id)) {
            return Some(chosen);
        }
        self.sessions
            .iter()
            .enumerate()
            .max_by_key(|(index, session)| {
                let system_pick = self.system_current == Some(session.id);
                // The earliest session wins a full tie.
                (
                    session.sounding,
                    session.active_ms,
                    system_pick,
                    Reverse(*index),
                )
            })
            .map(|(_, session)| session)
    }

    /// The session the user picked, while it exists.
    pub const fn chosen(&self) -> Option<SessionId> {
        self.chosen
    }

    /// Makes a session the current one until the user picks another or it
    /// goes away. Returns whether the current session changed.
    pub fn choose(&mut self, id: SessionId) -> bool {
        if self.session(id).is_none() {
            return false;
        }
        self.pick(Some(id))
    }

    /// Lets the panel pick the current session by itself again. Returns
    /// whether the current session changed.
    pub fn clear_choice(&mut self) -> bool {
        self.pick(None)
    }

    fn pick(&mut self, chosen: Option<SessionId>) -> bool {
        let before = self.current().map(Session::id);
        self.chosen = chosen;
        self.current().map(Session::id) != before
    }

    fn add(&mut self, snapshot: Snapshot, now_ms: u64) -> Change {
        let Some(known) = self.session_mut(snapshot.id) else {
            self.sessions.push(Session::new(snapshot, now_ms));
            return Change::CHANGED;
        };
        // Playback first: the timeline is counted from how it plays.
        let mut change = known.set_playback(snapshot.playback, now_ms);
        change = change.or(known.set_track(snapshot.track, now_ms));
        if let Some(reading) = snapshot.timeline {
            change = change.or(known.set_timeline(reading, now_ms));
        }
        change
    }

    fn remove(&mut self, id: SessionId) -> Change {
        let count = self.sessions.len();
        self.sessions.retain(|session| session.id != id);
        if self.chosen == Some(id) {
            self.chosen = None;
        }
        if self.system_current == Some(id) {
            self.system_current = None;
        }
        if self.sessions.len() == count {
            Change::NONE
        } else {
            Change::CHANGED
        }
    }

    fn on_session(&mut self, id: SessionId, act: impl FnOnce(&mut Session) -> Change) -> Change {
        self.session_mut(id).map_or(Change::NONE, act)
    }

    fn session_mut(&mut self, id: SessionId) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|session| session.id == id)
    }
}
