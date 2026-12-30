//! Type: five sizes, three weights, and the fonts that carry them.
//!
//! Sizes and line heights are in DIPs. Every line height is a multiple of
//! the 4 px grid, so text set in rows and controls keeps the rhythm of the
//! rest of the layout.

/// How heavy a text is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semibold,
    Bold,
}

impl Weight {
    /// The weight on the scale fonts use, from 1 to 999.
    pub const fn value(self) -> i32 {
        match self {
            Self::Regular => 400,
            Self::Semibold => 600,
            Self::Bold => 700,
        }
    }
}

/// One way of setting text. Everything the renderer needs to choose a font
/// and to place the lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size.
    pub size: f32,
    /// Distance from one baseline to the next. A single line is this high.
    pub line: f32,
    pub weight: Weight,
    /// Digits that are all equally wide, so a clock or a counter does not
    /// shift when a number changes.
    pub tabular: bool,
}

impl TextStyle {
    const fn new(size: f32, line: f32, weight: Weight) -> Self {
        Self {
            size,
            line,
            weight,
            tabular: false,
        }
    }

    /// The same style in another weight.
    pub const fn weight(self, weight: Weight) -> Self {
        Self { weight, ..self }
    }

    /// The same style, semibold: for the one thing in a row that matters.
    pub const fn strong(self) -> Self {
        self.weight(Weight::Semibold)
    }

    /// The same style, `factor` times as large, lines and all: for the
    /// few places that cannot follow the text size setting to its end.
    pub fn resized(self, factor: f32) -> Self {
        Self {
            size: self.size * factor,
            line: self.line * factor,
            ..self
        }
    }

    /// The same style with digits of equal width.
    pub const fn tabular(self) -> Self {
        Self {
            tabular: true,
            ..self
        }
    }
}

/// Small print: section headers, times, second lines, tooltips.
pub const CAPTION: TextStyle = TextStyle::new(12.0, 16.0, Weight::Regular);

/// The size almost everything is set in.
pub const BODY: TextStyle = TextStyle::new(14.0, 20.0, Weight::Regular);

/// The name of the thing a zone is about: a track, a note, a session.
pub const TITLE: TextStyle = TextStyle::new(16.0, 20.0, Weight::Semibold);

/// One word that leads a zone, such as the month above the week.
pub const HEADLINE: TextStyle = TextStyle::new(20.0, 24.0, Weight::Semibold);

/// Large figures: a clock, a countdown, today's date.
pub const DISPLAY: TextStyle = TextStyle::new(28.0, 32.0, Weight::Semibold);

/// Every size, smallest first. There are five, and no text uses another.
pub const SIZES: [TextStyle; 5] = [CAPTION, BODY, TITLE, HEADLINE, DISPLAY];

/// Segoe UI Variable comes in three cuts, each drawn for a range of sizes:
/// sturdier and wider apart when small, finer when large. Windows 11 has it.
pub const FAMILY_SMALL: &str = "Segoe UI Variable Small";
pub const FAMILY_TEXT: &str = "Segoe UI Variable Text";
pub const FAMILY_DISPLAY: &str = "Segoe UI Variable Display";

/// The font of Windows 10, used for every size where the variable one is
/// missing.
pub const FAMILY_FALLBACK: &str = "Segoe UI";

/// Sizes up to this one are set in the small cut.
pub const SMALL_CUT_UNTIL: f32 = 12.5;

/// Sizes from this one on are set in the display cut.
pub const DISPLAY_CUT_FROM: f32 = 20.0;

/// Height of capital letters as a share of the font size, for a font that
/// does not say. Close to that of Segoe UI.
pub const CAP_HEIGHT_FALLBACK: f32 = 0.7;

/// The range of the text size setting of Windows (Accessibility, Text
/// size), as a factor: 100% to 225%.
pub const TEXT_SCALE_MIN: f32 = 1.0;
pub const TEXT_SCALE_MAX: f32 = 2.25;

/// How many laid-out texts are kept between frames. An open page shows a
/// few dozen; this leaves room for a second page sliding in and for the
/// single characters of rolling numbers.
pub const LAYOUT_CACHE: usize = 256;

/// The language text is shaped for when it does not say so itself. It only
/// picks between regional forms of a glyph, never the script or the font.
pub const LOCALE: &str = "en-us";

// The cuts cover the sizes as Windows uses them: captions in the small
// cut, body and titles in the text cut, headlines and up in the display cut.
const _: () = assert!(CAPTION.size <= SMALL_CUT_UNTIL);
const _: () = assert!(BODY.size > SMALL_CUT_UNTIL && TITLE.size < DISPLAY_CUT_FROM);
const _: () = assert!(HEADLINE.size >= DISPLAY_CUT_FROM);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::kit::GRID;

    #[test]
    fn sizes_grow_and_line_heights_sit_on_the_grid() {
        for pair in SIZES.windows(2) {
            assert!(pair[0].size < pair[1].size);
        }
        for style in SIZES {
            assert_eq!(style.line % GRID, 0.0, "{style:?}");
            assert!(style.line > style.size, "{style:?}");
        }
    }

    #[test]
    fn variants_change_one_thing() {
        let strong = BODY.strong();
        assert_eq!(strong.weight, Weight::Semibold);
        assert_eq!((strong.size, strong.line), (BODY.size, BODY.line));
        assert_eq!((BODY.tabular, BODY.tabular().tabular), (false, true));
        assert_eq!(BODY.weight(Weight::Bold).weight.value(), 700);
    }
}
