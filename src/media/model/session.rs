//! One media session: what it plays, how, and where it is on its timeline.

use super::Change;
use crate::media::controls::Command;
use crate::media::report::{Playback, SessionId, Snapshot, Status, Track};
use crate::media::timeline::{Motion, Timeline, TimelineReading};
use crate::theme::media as tuning;

/// A seek the user asked for and the app has not confirmed yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PendingSeek {
    /// The timeline as it will be if the app does what was asked.
    pub(super) timeline: Timeline,
    pub(super) asked_ms: u64,
}

impl PendingSeek {
    pub(super) fn is_over(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.asked_ms) >= tuning::SEEK_SETTLE_MS
    }
}

/// What a progress bar is drawn in: start, end and the stretch the user
/// can seek within.
type Frame = (u64, u64, Option<(u64, u64)>);

/// One app that plays something.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub(super) id: SessionId,
    pub(super) app_id: String,
    pub(super) track: Track,
    /// The last track that had words, to tell a new piece from the gap
    /// between two pieces.
    pub(super) piece: Track,
    pub(super) playback: Playback,
    pub(super) timeline: Option<Timeline>,
    pub(super) seek: Option<PendingSeek>,
    /// Playing, or between two tracks while it was playing.
    pub(super) sounding: bool,
    pub(super) active_ms: u64,
}

impl Session {
    pub(super) fn new(snapshot: Snapshot, now_ms: u64) -> Self {
        Self {
            id: snapshot.id,
            app_id: snapshot.app_id,
            piece: snapshot.track.clone(),
            track: snapshot.track,
            playback: snapshot.playback,
            timeline: snapshot
                .timeline
                .map(|reading| Timeline::new(reading, now_ms)),
            seek: None,
            sounding: snapshot.playback.status == Status::Playing,
            active_ms: now_ms,
        }
    }

    pub const fn id(&self) -> SessionId {
        self.id
    }

    /// The app the session belongs to, as Windows names it.
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    pub const fn track(&self) -> &Track {
        &self.track
    }

    pub const fn playback(&self) -> &Playback {
        &self.playback
    }

    /// `None` until the session reports one, and for a moment after it
    /// moved on to a track it has not reported a timeline for yet.
    pub const fn timeline(&self) -> Option<&Timeline> {
        self.timeline.as_ref()
    }

    pub fn is_playing(&self) -> bool {
        self.playback.status == Status::Playing
    }

    /// When the session last started, stopped or changed track. For a
    /// paused session, the time since then is how long it has been quiet.
    pub const fn active_ms(&self) -> u64 {
        self.active_ms
    }

    pub fn motion(&self) -> Motion {
        Motion::new(self.is_playing(), self.playback.rate)
    }

    /// Where the session is at `now_ms`. Right after a seek this is where
    /// the user asked it to be, until the app reports for itself.
    pub fn position_ms(&self, now_ms: u64) -> Option<u64> {
        let reported = self.timeline.as_ref()?;
        let timeline = match &self.seek {
            Some(seek) if !seek.is_over(now_ms) => &seek.timeline,
            _ => reported,
        };
        Some(timeline.position_ms(now_ms, self.motion()))
    }

    /// What the play button should send: a session that only offers a
    /// toggle gets the toggle.
    pub fn play_pause(&self) -> Option<Command> {
        let wanted = if self.is_playing() {
            Command::Pause
        } else {
            Command::Play
        };
        [wanted, Command::TogglePlayPause]
            .into_iter()
            .find(|command| self.playback.controls.allows(*command))
    }

    pub(super) fn set_track(&mut self, track: Track, now_ms: u64) -> Change {
        if self.track == track {
            return Change::NONE;
        }
        let new_piece = !track.is_blank() && !self.piece.same_piece(&track);
        if new_piece {
            self.active_ms = now_ms;
            self.seek = None;
            let stale = |timeline: &Timeline| {
                now_ms.saturating_sub(timeline.reported_ms()) > tuning::TRACK_TIMELINE_FRESH_MS
            };
            if self.timeline.as_ref().is_some_and(stale) {
                self.timeline = None;
            }
        }
        if !track.is_blank() {
            self.piece = track.clone();
        }
        self.track = track;
        Change {
            track_changed: new_piece,
            ..Change::CHANGED
        }
    }

    pub(super) fn set_playback(&mut self, playback: Playback, now_ms: u64) -> Change {
        if self.playback == playback {
            return Change::NONE;
        }
        let old_motion = self.motion();
        let old_status = self.playback.status;
        self.playback = playback;
        if self.motion() != old_motion {
            // Whatever was played or not played until now stays counted
            // the old way.
            if let Some(timeline) = &mut self.timeline {
                timeline.settle(now_ms, old_motion);
            }
            if let Some(seek) = &mut self.seek {
                seek.timeline.settle(now_ms, old_motion);
            }
        }
        if playback.status != old_status {
            self.active_ms = now_ms;
            self.sounding = match playback.status {
                Status::Playing => true,
                Status::Changing => self.sounding,
                _ => false,
            };
        }
        Change::CHANGED
    }

    pub(super) fn set_timeline(&mut self, reading: TimelineReading, now_ms: u64) -> Change {
        let before = self.shown(now_ms);
        let timeline = Timeline::new(reading, now_ms);
        let motion = self.motion();
        if let Some(seek) = &self.seek {
            let asked = seek.timeline.position_ms(now_ms, motion);
            let got = timeline.position_ms(now_ms, motion);
            if seek.is_over(now_ms) || asked.abs_diff(got) <= tuning::SEEK_CONFIRM_WITHIN_MS {
                self.seek = None;
            }
        }
        self.timeline = Some(timeline);
        let after = self.shown(now_ms);
        // A report that only confirms what was already shown is no reason
        // to draw.
        let same = match (before, after) {
            (Some((old_at, old_frame)), Some((new_at, new_frame))) => {
                old_frame == new_frame && old_at.abs_diff(new_at) <= tuning::POSITION_JITTER_MS
            }
            _ => false,
        };
        if same { Change::NONE } else { Change::CHANGED }
    }

    /// What the progress bar shows: the position, and what it is drawn in.
    fn shown(&self, now_ms: u64) -> Option<(u64, Frame)> {
        let timeline = self.timeline.as_ref()?;
        let frame = (
            timeline.start_ms(),
            timeline.end_ms(),
            timeline.seek_range(),
        );
        Some((self.position_ms(now_ms)?, frame))
    }
}
