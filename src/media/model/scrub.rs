//! Seeking, and dragging along the progress bar: the bar follows the drag
//! at once, and the session is asked to seek only when the user lets go.

use super::session::PendingSeek;
use super::{Media, Session};
use crate::media::controls::{Command, Control};
use crate::media::report::SessionId;

/// A drag along the progress bar that the user has not let go of yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scrub {
    pub session: SessionId,
    /// Where the bar shows the position while the drag lasts.
    pub position_ms: u64,
}

impl Session {
    /// The position nearest to `position_ms` that the session can seek
    /// to. `None` when it cannot seek at all.
    fn seek_target(&self, position_ms: u64) -> Option<u64> {
        if !self.playback.controls.has(Control::Seek) {
            return None;
        }
        self.timeline.as_ref()?.clamp_seek(position_ms)
    }
}

impl Media {
    /// Starts a drag where the session is now. Returns `false`, and
    /// changes nothing, when the session cannot seek.
    pub fn begin_scrub(&mut self, id: SessionId, now_ms: u64) -> bool {
        let start = self
            .session(id)
            .and_then(|session| session.seek_target(session.position_ms(now_ms)?));
        let Some(position_ms) = start else {
            return false;
        };
        self.scrub = Some(Scrub {
            session: id,
            position_ms,
        });
        true
    }

    /// Moves the drag. Returns whether the bar shows another position now.
    pub fn scrub_to(&mut self, position_ms: u64) -> bool {
        let Some(scrub) = self.scrub else {
            return false;
        };
        let target = self
            .session(scrub.session)
            .and_then(|session| session.seek_target(position_ms));
        let Some(target) = target else {
            return false;
        };
        self.scrub = Some(Scrub {
            position_ms: target,
            ..scrub
        });
        target != scrub.position_ms
    }

    /// Ends the drag: returns the session and the command to send it.
    pub fn end_scrub(&mut self, now_ms: u64) -> Option<(SessionId, Command)> {
        let scrub = self.scrub.take()?;
        let command = self.seek(scrub.session, scrub.position_ms, now_ms)?;
        Some((scrub.session, command))
    }

    /// Drops the drag without seeking. Returns whether there was one.
    pub fn cancel_scrub(&mut self) -> bool {
        self.scrub.take().is_some()
    }

    pub const fn scrub(&self) -> Option<Scrub> {
        self.scrub
    }

    /// Asks for a seek without a drag, as for a click on the bar or an
    /// arrow key. Returns the command to send. Until the app reports its
    /// own position, the session shows the one that was asked for.
    pub fn seek(&mut self, id: SessionId, position_ms: u64, now_ms: u64) -> Option<Command> {
        let session = self.session_mut(id)?;
        let target = session.seek_target(position_ms)?;
        let timeline = session.timeline?.moved_to(target, now_ms);
        session.seek = Some(PendingSeek {
            timeline,
            asked_ms: now_ms,
        });
        Some(Command::Seek {
            position_ms: target,
        })
    }

    /// The position the progress bar of a session shows at `now_ms`: the
    /// drag while there is one, the session's own position otherwise.
    pub fn position_ms(&self, id: SessionId, now_ms: u64) -> Option<u64> {
        match self.scrub {
            Some(scrub) if scrub.session == id => Some(scrub.position_ms),
            _ => self.session(id)?.position_ms(now_ms),
        }
    }

    /// Keeps a drag honest after an update about `subject`: it ends when
    /// its session is gone, can no longer seek or moved on to another
    /// track, and otherwise stays within what the session allows now.
    /// Returns whether the drag changed.
    pub(super) fn check_scrub(&mut self, subject: Option<SessionId>, track_changed: bool) -> bool {
        let Some(scrub) = self.scrub else {
            return false;
        };
        let other_track = track_changed && subject == Some(scrub.session);
        let kept = self
            .session(scrub.session)
            .filter(|_| !other_track)
            .and_then(|session| session.seek_target(scrub.position_ms))
            .map(|position_ms| Scrub {
                position_ms,
                ..scrub
            });
        let changed = kept != self.scrub;
        self.scrub = kept;
        changed
    }
}
