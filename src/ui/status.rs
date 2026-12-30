//! What a zone shows when it has nothing to list: it is empty, it is
//! still loading, or it failed.

use super::button::Button;
use super::label::Tone;
use super::{Id, Role, Ui};
use crate::geometry::{Point, Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::render::text::{Fit, Layout};
use crate::theme::kit::{CONTROL, SPACE, SPACE_TIGHT, SPACE_WIDE, STATE_ICON, STATE_WIDTH};
use crate::theme::typography::{BODY, CAPTION};

/// The most lines the two sentences of a state run to. What went wrong
/// has to stay readable, so the first one may wrap once.
const TITLE_LINES: u32 = 2;
const DETAIL_LINES: u32 = 3;

/// What stands above the words of a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    None,
    /// A ring that goes round: still loading.
    Busy,
    /// An icon in a tone: quiet for "nothing here", loud for "failed".
    Icon(Icon, Tone),
}

/// The state of a whole zone, in one short sentence and, when there is
/// more to say, a second one.
#[derive(Clone, Copy, Debug)]
pub struct Status<'t> {
    pub title: &'t str,
    pub detail: &'t str,
    pub mark: Mark,
    /// A button under the words: try again, add the first one.
    pub action: Option<(Id, &'t str)>,
}

impl<'t> Status<'t> {
    /// Nothing to show here, and that is fine.
    pub const fn empty(title: &'t str, detail: &'t str) -> Self {
        Self {
            title,
            detail,
            mark: Mark::None,
            action: None,
        }
    }

    /// Still fetching what belongs here.
    pub const fn loading(title: &'t str) -> Self {
        Self {
            title,
            detail: "",
            mark: Mark::Busy,
            action: None,
        }
    }

    /// It went wrong: what happened, and what the user can do.
    pub const fn failed(title: &'t str, detail: &'t str) -> Self {
        Self::empty(title, detail)
    }

    pub const fn icon(self, icon: Icon, tone: Tone) -> Self {
        Self {
            mark: Mark::Icon(icon, tone),
            ..self
        }
    }

    pub const fn action(self, id: Id, label: &'t str) -> Self {
        Self {
            action: Some((id, label)),
            ..self
        }
    }
}

/// The heights of the four parts of a state, each with the space above
/// it: mark, first sentence, second sentence, button.
fn stack(mark: bool, title: f32, detail: Option<f32>, action: bool) -> [f32; 4] {
    [
        if mark { STATE_ICON + SPACE } else { 0.0 },
        title,
        detail.map_or(0.0, |detail| SPACE_TIGHT + detail),
        if action { SPACE_WIDE + CONTROL } else { 0.0 },
    ]
}

/// The parts of a state that fit in its zone, laid out.
struct Parts {
    mark: Mark,
    title: Layout,
    detail: Option<Layout>,
    heights: [f32; 4],
}

impl Ui<'_> {
    /// Lays out what fits in a zone of `width` by `height`. When large
    /// text leaves no room for all of it the mark goes first, then as many
    /// lines of the second sentence as it takes: what is the matter and
    /// what the user can do about it stay.
    fn state_parts(&self, status: &Status<'_>, width: f32, height: f32) -> Result<Parts> {
        let fit = Fit::lines(width, TITLE_LINES).centered();
        let title = self.text.layout(status.title, BODY.strong(), fit)?;
        let detail = |lines: u32| match status.detail {
            "" => Ok(None),
            _ if lines == 0 => Ok(None),
            words => {
                let fit = Fit::lines(width, lines).centered();
                self.text.layout(words, CAPTION, fit).map(Some)
            }
        };
        let measure = |mark: Mark, detail: &Option<Layout>| {
            stack(
                mark != Mark::None,
                title.size().height,
                detail.as_ref().map(|detail| detail.size().height),
                status.action.is_some(),
            )
        };
        let fits = |heights: &[f32; 4]| heights.iter().sum::<f32>() <= height;
        let mut parts = (status.mark, detail(DETAIL_LINES)?);
        let mut heights = measure(parts.0, &parts.1);
        if !fits(&heights) {
            parts.0 = Mark::None;
            heights = measure(parts.0, &parts.1);
        }
        if !fits(&heights) {
            let left = height - heights[0] - heights[1] - heights[3] - SPACE_TIGHT;
            let line = self.text.scaled(CAPTION).line;
            parts.1 = detail((left / line).floor().max(0.0) as u32)?;
            heights = measure(parts.0, &parts.1);
        }
        Ok(Parts {
            mark: parts.0,
            title,
            detail: parts.1,
            heights,
        })
    }

    /// Draws a state in the middle of `rect`: mark, words, button, each
    /// centred under the other.
    pub fn status(&mut self, id: Id, rect: Rect, status: Status<'_>) -> Result<()> {
        let palette = self.env.palette;
        let width = rect.width().min(STATE_WIDTH);
        let Parts {
            mark,
            title,
            detail,
            heights,
        } = self.state_parts(&status, width, rect.height())?;
        let column = rect.centered(Size::new(width, heights.iter().sum()));
        let column = self.snap_rect(column);
        self.frame
            .add(id, Role::Status, column)
            .name(status.title)
            .also(&[status.detail]);
        let middle = column.center().x;
        let mut top = column.top();
        let square = Rect::new(middle - STATE_ICON / 2.0, top, STATE_ICON, STATE_ICON);
        match mark {
            Mark::Busy => self.progress_ring(id.child("busy"), square, status.title, None)?,
            Mark::Icon(icon, tone) => self.icon(square, icon, Style::Outline, tone)?,
            Mark::None => {}
        }
        top += heights[0];
        let origin = Point::new(column.left(), self.snap(top));
        self.painter.text(&title, origin, palette.text);
        top += heights[1];
        if let Some(detail) = detail {
            let origin = Point::new(column.left(), self.snap(top + SPACE_TIGHT));
            self.painter.text(&detail, origin, palette.text_secondary);
        }
        top += heights[2];
        if let Some((action, label)) = status.action {
            let wide = self.button_width(label)?.min(width);
            let button = Rect::new(middle - wide / 2.0, top + SPACE_WIDE, wide, CONTROL);
            self.button(action, button, Button::new(label))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_of_one_sentence_is_as_high_as_its_words() {
        assert_eq!(stack(false, 20.0, None, false), [0.0, 20.0, 0.0, 0.0]);
    }

    #[test]
    fn every_part_brings_the_space_above_it() {
        let heights = stack(true, 40.0, Some(48.0), true);
        assert_eq!(heights[0], STATE_ICON + SPACE);
        assert_eq!(heights[2], SPACE_TIGHT + 48.0);
        assert_eq!(heights[3], SPACE_WIDE + CONTROL);
    }

    #[test]
    fn the_kinds_of_state_differ_in_their_mark() {
        assert_eq!(Status::empty("a", "b").mark, Mark::None);
        assert_eq!(Status::loading("a").mark, Mark::Busy);
        let quiet = Status::empty("a", "b").icon(Icon::Note, Tone::Tertiary);
        assert_eq!(quiet.mark, Mark::Icon(Icon::Note, Tone::Tertiary));
        let failed = Status::failed("a", "b").action(Id::new("again"), "c");
        assert_eq!(failed.action, Some((Id::new("again"), "c")));
    }
}
