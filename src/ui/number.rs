//! A number whose digits roll when it changes: a clock, a counter.

use super::label::Tone;
use super::{Id, Role, Ui};
use crate::geometry::{Point, Rect};
use crate::motion::{Animated, Pace, Roll, RollDirection};
use crate::render::text::{Fit, TextAlign};
use crate::render::{Fade, Result};
use crate::theme::kit::ROLL_EDGE;
use crate::theme::motion::{ROLL, SETTLE_FRACTION};
use crate::theme::{Color, TextStyle};

/// A text of digits, and the roll from what it showed before.
#[derive(Clone, Debug)]
pub struct Rolling {
    text: String,
    roll: Option<Roll>,
    /// How far the roll is, from 0 to 1.
    progress: Animated,
}

impl Rolling {
    /// A number that stands still at `text`.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            roll: None,
            progress: Animated::new(1.0).with_precision(SETTLE_FRACTION),
        }
    }

    /// What it shows, or is rolling to.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Shows `text` from `now` on. Digits that change roll up when the
    /// number grew and down when it shrank.
    pub fn set(&mut self, text: &str, now: f64, pace: Pace) {
        if text != self.text {
            let roll = Roll::between(&self.text, text);
            self.start(roll, text, now, pace);
        }
    }

    /// Like [`Rolling::set`] with the direction given: for a clock that
    /// goes from 23:59 to 00:00 and still counts up.
    pub fn set_toward(&mut self, text: &str, direction: RollDirection, now: f64, pace: Pace) {
        if text != self.text {
            let roll = Roll::toward(&self.text, text, direction);
            self.start(roll, text, now, pace);
        }
    }

    fn start(&mut self, roll: Roll, text: &str, now: f64, pace: Pace) {
        text.clone_into(&mut self.text);
        self.roll = Some(roll);
        self.progress.set(0.0);
        self.progress.retarget(now, 1.0, ROLL, pace);
    }

    /// Whether every digit has arrived.
    pub fn is_settled(&self, now: f64) -> bool {
        self.roll.is_none() || self.progress.is_settled(now)
    }

    /// The roll that is under way at `now`, and how far it is.
    fn rolling(&self, now: f64) -> Option<(&Roll, f32)> {
        let roll = self.roll.as_ref().filter(|_| !self.is_settled(now))?;
        Some((roll, self.progress.sample(now).value.clamp(0.0, 1.0)))
    }
}

impl Ui<'_> {
    /// Draws a rolling number on one line in `rect`. Its figures are all
    /// equally wide, so nothing beside it moves when it changes.
    pub fn number(
        &mut self,
        id: Id,
        rect: Rect,
        number: &Rolling,
        style: TextStyle,
        tone: Tone,
        align: TextAlign,
    ) -> Result<()> {
        let style = style.tabular();
        let color = tone.color(self.env.palette);
        self.frame.add(id, Role::Text, rect).name(number.text());
        let Some((roll, progress)) = number.rolling(self.env.now) else {
            self.words(rect, number.text(), style, color, 1, align)?;
            return Ok(());
        };
        self.animate();
        let line = self.text.scaled(style).line;
        let top = self.snap(rect.top() + (rect.height() - line) / 2.0);
        let width = self.rolling_width(roll, progress, style)?;
        let mut left = match align {
            TextAlign::Start => rect.left(),
            TextAlign::Center => rect.center().x - width / 2.0,
            TextAlign::End => rect.right() - width,
        };
        let window = self.snap_rect(Rect::new(rect.left(), top, rect.width(), line));
        // Digits come and go through a soft edge, not a cut.
        let edge = Fade::Vertical(line * ROLL_EDGE, line * ROLL_EDGE);
        let painter = self.painter;
        painter.fade(window, edge, || {
            for (index, cell) in roll.cells().iter().enumerate() {
                let rolled = roll.cell_progress(index, progress);
                let offsets = roll.offsets(index, progress);
                let from = self.glyph_width(cell.from, style)?;
                let to = self.glyph_width(cell.to, style)?;
                let room = from + (to - from) * rolled;
                let leaving = (cell.from, offsets.outgoing, 1.0 - rolled);
                let arriving = (cell.to, offsets.incoming, rolled);
                let parts = if cell.moves() {
                    [Some(leaving), Some(arriving)]
                } else {
                    [Some((cell.to, 0.0, 1.0)), None]
                };
                for (glyph, offset, opacity) in parts.into_iter().flatten() {
                    let origin = Point::new(left, top + offset * line);
                    self.digit(glyph, style, room, origin, color.faded(opacity))?;
                }
                left += room;
            }
            Ok(())
        })
    }

    /// Draws one character in the middle of the `room` it has.
    fn digit(
        &self,
        glyph: Option<char>,
        style: TextStyle,
        room: f32,
        origin: Point,
        color: Color,
    ) -> Result<()> {
        let Some(glyph) = glyph else {
            return Ok(());
        };
        let mut bytes = [0; 4];
        let fit = Fit::line(room.max(1.0)).centered();
        let layout = self
            .text
            .layout(glyph.encode_utf8(&mut bytes), style, fit)?;
        self.painter.text(&layout, origin, color);
        Ok(())
    }

    /// The width of a rolling number in this moment: on its way from the
    /// width of the old text to that of the new one.
    fn rolling_width(&self, roll: &Roll, progress: f32, style: TextStyle) -> Result<f32> {
        let mut width = 0.0;
        for (index, cell) in roll.cells().iter().enumerate() {
            let rolled = roll.cell_progress(index, progress);
            let from = self.glyph_width(cell.from, style)?;
            let to = self.glyph_width(cell.to, style)?;
            width += from + (to - from) * rolled;
        }
        Ok(width)
    }

    /// The width of one character; nothing for a place that is empty.
    fn glyph_width(&self, glyph: Option<char>, style: TextStyle) -> Result<f32> {
        let Some(glyph) = glyph else {
            return Ok(0.0);
        };
        let mut bytes = [0; 4];
        self.width_of(glyph.encode_utf8(&mut bytes), style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stands_still_until_it_changes() {
        let mut number = Rolling::new("41");
        assert!(number.is_settled(0.0));
        assert!(number.rolling(0.0).is_none());
        number.set("41", 1.0, Pace::Full);
        assert!(number.is_settled(1.0));
    }

    #[test]
    fn a_change_rolls_and_then_rests() {
        let mut number = Rolling::new("41");
        number.set("42", 1.0, Pace::Full);
        assert_eq!(number.text(), "42");
        assert!(!number.is_settled(1.0));
        let (roll, progress) = number.rolling(1.1).unwrap();
        assert_eq!(roll.direction(), RollDirection::Up);
        assert!(progress > 0.0 && progress < 1.0);
        assert!(number.is_settled(9.0));
        assert!(number.rolling(9.0).is_none());
    }

    #[test]
    fn a_smaller_number_rolls_down_unless_told_otherwise() {
        let mut number = Rolling::new("59");
        number.set("00", 1.0, Pace::Full);
        assert_eq!(
            number.rolling(1.1).unwrap().0.direction(),
            RollDirection::Down
        );
        let mut clock = Rolling::new("59");
        clock.set_toward("00", RollDirection::Up, 1.0, Pace::Full);
        assert_eq!(clock.rolling(1.1).unwrap().0.direction(), RollDirection::Up);
    }

    #[test]
    fn with_animations_off_it_changes_at_once() {
        let mut number = Rolling::new("41");
        number.set("42", 1.0, Pace::Reduced);
        assert_eq!(number.text(), "42");
        assert!(number.is_settled(1.0));
    }
}
