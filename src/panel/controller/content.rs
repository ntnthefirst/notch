//! When what stands on the panel is drawn: with every frame of a moving
//! shell, for as long as something on it moves, at a moment it asked for,
//! and when it changed. Once nothing of that is left no timer runs.

use super::{Command, Controller, TimerId};
use crate::panel::clock::Tick;
use crate::theme::clock::SECOND_MS;
use crate::theme::panel::{FRAME_MS, REDRAW_FIRST_MS, REDRAW_LAST_MS};
use crate::ui::Needs;

/// What is known about the content of the last frame.
#[derive(Debug, Default)]
pub(super) struct Drawn {
    /// The shell was on its way in the last frame. Where it arrives is
    /// still to be drawn, or the panel still has to leave the screen.
    pub(super) midway: bool,
    /// Something on the panel moves.
    pub(super) moves: bool,
    /// Something changed since the last frame, which was only just drawn.
    pub(super) stale: bool,
    /// When the last frame was asked for, in milliseconds.
    pub(super) at: Option<u64>,
    /// When the content wants to be drawn again by itself.
    wake: Option<u64>,
    /// How long the next attempt waits, after frames that failed.
    retry_ms: Option<u32>,
}

impl Controller {
    /// A frame is on screen, and its content asks for `needs`.
    pub fn drawn(&mut self, now: Tick, needs: Needs) -> Vec<Command> {
        let mut out = Vec::new();
        if !self.visible {
            return out;
        }
        self.drawn.moves = needs.animating;
        self.drawn.retry_ms = None;
        // While something moves every frame says again what it needs.
        let wake = needs.wake_at.filter(|_| !needs.animating).map(to_ms);
        self.wake_at(now, wake, &mut out);
        self.settle_frames(now, &mut out);
        out
    }

    /// A frame could not be drawn. It is tried again after a while, and
    /// after a longer while each time it fails again.
    pub fn undrawn(&mut self, now: Tick) -> Vec<Command> {
        let mut out = Vec::new();
        if !self.visible {
            return out;
        }
        self.drawn.moves = false;
        let wait = self.drawn.retry_ms.unwrap_or(REDRAW_FIRST_MS);
        self.drawn.retry_ms = Some(wait.saturating_mul(2).min(REDRAW_LAST_MS));
        self.wake_at(now, Some(now.millis() + u64::from(wait)), &mut out);
        self.settle_frames(now, &mut out);
        out
    }

    /// Something on the panel changed. It is drawn at once, unless a frame
    /// was only just drawn: then with the next one.
    pub fn redraw(&mut self, now: Tick) -> Vec<Command> {
        let mut out = Vec::new();
        if !self.visible || self.animating {
            // Nothing shows, or a frame is on its way.
            return out;
        }
        let just_drawn = self
            .drawn
            .at
            .is_some_and(|at| now.millis().saturating_sub(at) < u64::from(FRAME_MS));
        if just_drawn {
            self.drawn.stale = true;
            self.settle_frames(now, &mut out);
        } else {
            self.step(now, &mut out);
        }
        out
    }

    /// The moment the content asked for has come.
    pub fn content_due(&mut self, now: Tick) -> Vec<Command> {
        let mut out = Vec::new();
        let Some(due) = self.drawn.wake.take() else {
            return out;
        };
        if now.millis() < due {
            // Fired early, or left over from an earlier wait.
            self.wake_at(now, Some(due), &mut out);
        } else {
            self.step(now, &mut out);
        }
        out
    }

    /// Nothing shows any more: nothing has to be drawn either.
    pub(super) fn forget_content(&mut self, out: &mut Vec<Command>) {
        if self.drawn.wake.is_some() {
            out.push(Command::StopTimer(TimerId::Content));
        }
        self.drawn = Drawn::default();
    }

    fn wake_at(&mut self, now: Tick, due: Option<u64>, out: &mut Vec<Command>) {
        if due == self.drawn.wake {
            return;
        }
        self.drawn.wake = due;
        out.push(match due {
            Some(due) => {
                let wait = due.saturating_sub(now.millis());
                // Windows has a longest wait. Fired early, it is asked for
                // again.
                let wait = u32::try_from(wait).unwrap_or(u32::MAX).min(i32::MAX as u32);
                Command::StartTimer(TimerId::Content, wait)
            }
            None => Command::StopTimer(TimerId::Content),
        });
    }

    /// Keeps the frame timer running for exactly as long as there is
    /// something to draw again. A shell that arrives while a frame is being
    /// drawn is not done: that frame shows it short of its place.
    pub(super) fn settle_frames(&mut self, now: Tick, out: &mut Vec<Command>) {
        let moving = self.drawn.midway || !self.morph.is_settled(now.seconds());
        let wanted = self.visible && (moving || self.drawn.moves || self.drawn.stale);
        if wanted != self.animating {
            self.animating = wanted;
            out.push(if wanted {
                Command::StartTimer(TimerId::Frame, FRAME_MS)
            } else {
                Command::StopTimer(TimerId::Frame)
            });
        }
    }
}

/// A moment in seconds as milliseconds, not a moment too early.
fn to_ms(seconds: f64) -> u64 {
    // What is not a number becomes zero, and what is too large the end of
    // time.
    (seconds * SECOND_MS as f64).ceil() as u64
}
