//! Text, set with DirectWrite.
//!
//! A [`Typesetter`] turns a string and a [`TextStyle`](crate::theme::TextStyle)
//! into a [`Layout`]: text that has been shaped, broken into lines and
//! trimmed, and can be measured, hit-tested and drawn. Layouts are kept
//! between frames, so a page that shows the same words again asks
//! DirectWrite for nothing.
//!
//! Positions in a text are byte offsets into its UTF-8, as everywhere else
//! in the app. Text in any script is laid out: DirectWrite orders mixed
//! left-to-right and right-to-left runs itself and finds a font for what
//! the interface font lacks.

mod cache;
mod fonts;
mod layout;
mod typesetter;
mod units;

#[cfg(test)]
mod tests;

pub use layout::Layout;
pub use typesetter::Typesetter;

/// How many lines a text may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lines {
    /// One line. What does not fit ends in an ellipsis.
    One,
    /// Wrapped over at most this many lines; the last one ends in an
    /// ellipsis when there is more.
    AtMost(u32),
    /// Wrapped over as many lines as it takes.
    Any,
}

/// Where the lines stand in the width they are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

/// The room a text is laid out in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// The widest a line may be, in DIPs.
    pub width: f32,
    pub lines: Lines,
    pub align: TextAlign,
}

impl Fit {
    /// One line as long as the text is, never trimmed: for measuring.
    pub const FREE: Self = Self::line(f32::INFINITY);

    /// One line of at most `width`, trimmed with an ellipsis.
    pub const fn line(width: f32) -> Self {
        Self {
            width,
            lines: Lines::One,
            align: TextAlign::Start,
        }
    }

    /// At most `lines` lines of `width`, the last one trimmed.
    pub const fn lines(width: f32, lines: u32) -> Self {
        Self {
            width,
            lines: Lines::AtMost(lines),
            align: TextAlign::Start,
        }
    }

    /// As many lines of `width` as the text needs.
    pub const fn wrap(width: f32) -> Self {
        Self {
            width,
            lines: Lines::Any,
            align: TextAlign::Start,
        }
    }

    /// The same room with the lines centred in it.
    pub const fn centered(self) -> Self {
        Self {
            align: TextAlign::Center,
            ..self
        }
    }

    /// The same room with the lines against its far side.
    pub const fn trailing(self) -> Self {
        Self {
            align: TextAlign::End,
            ..self
        }
    }
}
