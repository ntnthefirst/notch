//! Words that only inform.

use super::{Id, Role, Ui};
use crate::geometry::Rect;
use crate::render::Result;
use crate::render::text::TextAlign;
use crate::theme::typography::BODY;
use crate::theme::{Color, Palette, TextStyle};

/// What a text is, which decides its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Primary,
    /// Second lines, times, labels beside a value.
    Secondary,
    /// Placeholders and headers.
    Tertiary,
    Disabled,
    Accent,
    /// Done, connected.
    Positive,
    /// Needs attention.
    Warning,
    /// Failed, or destroys something.
    Negative,
}

impl Tone {
    pub const fn color(self, palette: &Palette) -> Color {
        match self {
            Self::Primary => palette.text,
            Self::Secondary => palette.text_secondary,
            Self::Tertiary => palette.text_tertiary,
            Self::Disabled => palette.text_disabled,
            Self::Accent => palette.accent,
            Self::Positive => palette.positive,
            Self::Warning => palette.warning,
            Self::Negative => palette.negative,
        }
    }
}

/// A text and how it is set.
#[derive(Clone, Copy, Debug)]
pub struct Label<'t> {
    pub text: &'t str,
    pub style: TextStyle,
    pub tone: Tone,
    /// The most lines it takes. One line is centred between top and
    /// bottom of its rectangle; more start at the top.
    pub lines: u32,
    pub align: TextAlign,
    /// Its name among the elements. Without one it is named after its
    /// text, which is right as long as that stays the same: other words
    /// are then another element.
    pub id: Option<Id>,
}

impl<'t> Label<'t> {
    /// One line of body text, starting at the left.
    pub const fn new(text: &'t str) -> Self {
        Self {
            text,
            style: BODY,
            tone: Tone::Primary,
            lines: 1,
            align: TextAlign::Start,
            id: None,
        }
    }

    pub const fn style(self, style: TextStyle) -> Self {
        Self { style, ..self }
    }

    pub const fn tone(self, tone: Tone) -> Self {
        Self { tone, ..self }
    }

    pub const fn lines(self, lines: u32) -> Self {
        Self { lines, ..self }
    }

    pub const fn centered(self) -> Self {
        Self {
            align: TextAlign::Center,
            ..self
        }
    }

    pub const fn trailing(self) -> Self {
        Self {
            align: TextAlign::End,
            ..self
        }
    }

    pub const fn id(self, id: Id) -> Self {
        Self {
            id: Some(id),
            ..self
        }
    }
}

impl Ui<'_> {
    /// Draws a text in `rect` and returns the rectangle its lines cover.
    /// What does not fit across ends in an ellipsis; lines that are higher
    /// than `rect` stick out of it, and the element says so.
    pub fn label(&mut self, rect: Rect, label: Label<'_>) -> Result<Rect> {
        let color = label.tone.color(self.palette());
        let covered = self.words(
            rect,
            label.text,
            label.style,
            color,
            label.lines,
            label.align,
        )?;
        let id = label.id.unwrap_or(Id::of_words(label.text));
        let place = rect.union(&covered);
        self.frame.add(id, Role::Text, place).name(label.text);
        Ok(covered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::DARK;

    #[test]
    fn a_tone_is_a_role_of_the_palette() {
        assert_eq!(Tone::Primary.color(&DARK), DARK.text);
        assert_eq!(Tone::Secondary.color(&DARK), DARK.text_secondary);
        assert_eq!(Tone::Accent.color(&DARK), DARK.accent);
        assert_eq!(Tone::Negative.color(&DARK), DARK.negative);
    }

    #[test]
    fn a_label_starts_as_one_line_of_body_text() {
        let label = Label::new("Vandaag");
        assert_eq!(
            (label.lines, label.style, label.tone),
            (1, BODY, Tone::Primary)
        );
        let changed = label.lines(3).centered().tone(Tone::Secondary);
        assert_eq!(changed.lines, 3);
        assert_eq!(changed.align, TextAlign::Center);
        assert_eq!(changed.text, "Vandaag");
    }
}
