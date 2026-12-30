//! Where the text of a field lies and when its caret shows: the rules,
//! apart from the drawing.

use crate::geometry::{Point, Rect, Size};
use crate::render::Fade;
use crate::theme::kit::{CARET, FIELD_FADE};

/// Whether a caret that started blinking at `since` is on at `now`, and
/// when that changes next. It is on for one `period`, off for the next.
pub(super) fn blink(since: f64, now: f64, period: Option<f32>) -> (bool, Option<f64>) {
    let Some(period) = period.map(f64::from).filter(|period| *period > 0.0) else {
        return (true, None);
    };
    let elapsed = (now - since).max(0.0);
    let phase = (elapsed / period).floor();
    if !phase.is_finite() {
        return (true, None);
    }
    (phase % 2.0 == 0.0, Some(since + (phase + 1.0) * period))
}

/// How far the text has to be moved to keep the caret inside `room`,
/// starting from how far it was moved: no further than needed, so the
/// text does not jump while the caret walks through it.
pub(super) fn keep_in_view(
    shift: Point,
    caret: Rect,
    text: Size,
    room: Size,
    multiline: bool,
) -> Point {
    let along = |shift: f32, from: f32, to: f32, length: f32, room: f32| {
        let most = (length - room).max(0.0);
        let shift = if from < shift {
            from
        } else if to > shift + room {
            to - room
        } else {
            shift
        };
        shift.clamp(0.0, most)
    };
    if multiline {
        let y = along(
            shift.y,
            caret.top(),
            caret.bottom(),
            text.height,
            room.height,
        );
        Point::new(0.0, y)
    } else {
        let end = caret.left() + CARET;
        let x = along(shift.x, caret.left(), end, text.width + CARET, room.width);
        Point::new(x, 0.0)
    }
}

/// The sides at which a field fades out: those past which text is
/// hidden, so a cut never goes through a letter.
pub(super) fn edges(shift: Point, text: Size, room: Size, multiline: bool) -> Fade {
    let hidden = |shift: f32, length: f32, room: f32| {
        let before = shift.clamp(0.0, FIELD_FADE);
        let after = (length - shift - room).clamp(0.0, FIELD_FADE);
        (before, after)
    };
    if multiline {
        let (top, bottom) = hidden(shift.y, text.height, room.height);
        Fade::Vertical(top, bottom)
    } else {
        let (left, right) = hidden(shift.x, text.width, room.width);
        Fade::Horizontal(left, right)
    }
}
