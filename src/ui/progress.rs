//! How far something is: a bar, a ring, and the ring that only says
//! "busy".

use super::context::Shown;
use super::{Id, Role, Ui, Value};
use crate::geometry::Rect;
use crate::motion::Pace;
use crate::render::Result;
use crate::theme::kit::{PROGRESS_TRACK, RING_STROKE, SPINNER_SWEEP, SPINNER_TURN};

/// The share of a bar the moving piece covers when the progress is not
/// known.
const BUSY_PIECE: f32 = 0.3;

impl Ui<'_> {
    /// A bar over the width of `rect`, filled for `done` of its length,
    /// from 0 to 1. With `None` it only shows that something is going on.
    pub fn progress_bar(
        &mut self,
        id: Id,
        rect: Rect,
        name: &str,
        done: Option<f32>,
    ) -> Result<()> {
        let palette = self.env.palette;
        let shown = self.progress(id, rect, name, done);
        let groove = self.snap_rect(Rect::new(
            rect.left(),
            rect.center().y - PROGRESS_TRACK / 2.0,
            rect.width(),
            PROGRESS_TRACK,
        ));
        let round = groove.height() / 2.0;
        self.surface(groove, round, palette.track, palette.rim);
        let (from, to) = match done {
            Some(_) => (0.0, shown),
            None => busy_piece(self.turns()),
        };
        if to > from {
            // A piece shorter than the bar is high would not be round.
            let width = (groove.width() * (to - from)).max(groove.height());
            let left = (groove.left() + groove.width() * from).min(groove.right() - width);
            let piece = Rect::new(left, groove.top(), width, groove.height());
            self.painter.fill_rounded(piece, round, palette.accent);
        }
        Ok(())
    }

    /// A ring in the middle of `rect`, as large as fits, closed for `done`
    /// of its circle. With `None` a part of it goes round.
    pub fn progress_ring(
        &mut self,
        id: Id,
        rect: Rect,
        name: &str,
        done: Option<f32>,
    ) -> Result<()> {
        let palette = self.env.palette;
        let shown = self.progress(id, rect, name, done);
        let center = rect.center();
        let radius = (rect.width().min(rect.height()) - RING_STROKE) / 2.0;
        if radius <= 0.0 {
            return Ok(());
        }
        let painter = self.painter;
        painter.stroke_circle(center, radius, RING_STROKE, palette.track_line);
        let (from, sweep) = match done {
            Some(_) => (0.0, shown),
            None => (self.turns().unwrap_or(0.0), SPINNER_SWEEP),
        };
        painter.arc(center, radius, from, sweep, RING_STROKE, palette.accent)
    }

    /// Records a progress element and returns the share to show now: on
    /// its way to `done`, so a step forward is seen moving.
    fn progress(&mut self, id: Id, rect: Rect, name: &str, done: Option<f32>) -> f32 {
        let share = done.map(|done| {
            if done.is_finite() {
                done.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        let value = match share {
            Some(now) => Value::Range {
                now,
                min: 0.0,
                max: 1.0,
                step: 0.0,
            },
            None => Value::None,
        };
        self.frame
            .add(id, Role::Progress, rect)
            .name(name)
            .value(value);
        let levels = self.look(
            id,
            Shown {
                value: share.unwrap_or(0.0),
                ..Shown::default()
            },
        );
        levels.value.clamp(0.0, 1.0)
    }

    /// How many turns a busy ring has made at this moment, with a request
    /// for the next frame. `None` when animations are off: it stands
    /// still then, and nothing has to be drawn again.
    pub(super) fn turns(&mut self) -> Option<f32> {
        if self.env.pace == Pace::Reduced {
            return None;
        }
        self.animate();
        Some((self.env.now / f64::from(SPINNER_TURN)).fract() as f32)
    }
}

/// Where the moving piece of a busy bar starts and ends, as shares of the
/// bar, after `turns` passes: it enters at the left and leaves at the
/// right. Standing still it lies in the middle.
fn busy_piece(turns: Option<f32>) -> (f32, f32) {
    let Some(turns) = turns else {
        return ((1.0 - BUSY_PIECE) / 2.0, (1.0 + BUSY_PIECE) / 2.0);
    };
    let head = turns.fract() * (1.0 + BUSY_PIECE);
    ((head - BUSY_PIECE).max(0.0), head.min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_busy_piece_enters_at_the_left_and_leaves_at_the_right() {
        assert_eq!(busy_piece(Some(0.0)), (0.0, 0.0));
        let (from, to) = busy_piece(Some(0.5));
        assert!((to - from - BUSY_PIECE).abs() < 1.0e-6 && from > 0.0 && to < 1.0);
        let (from, to) = busy_piece(Some(0.999));
        assert!(from > 0.9 && to == 1.0);
    }

    #[test]
    fn standing_still_the_busy_piece_lies_in_the_middle() {
        let (from, to) = busy_piece(None);
        assert!((from + to - 1.0).abs() < 1.0e-6);
        assert!((to - from - BUSY_PIECE).abs() < 1.0e-6);
    }
}
