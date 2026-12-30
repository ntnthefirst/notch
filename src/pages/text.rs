//! Measuring text before placing it. The text size setting of Windows
//! enlarges every text up to 225%, so a page never assumes how wide or
//! how high a text is: it asks.
//!
//! The panel does not grow along, so not every text can. What the user
//! came to read is set in its plain style and follows the setting to the
//! end; a name beside a picture or a figure is set in [`name`], and what
//! frames the content, such as labels, headers and dates, in [`frame`].

use crate::render::Result;
use crate::render::text::Fit;
use crate::theme::TextStyle;
use crate::theme::pages::{FRAME_GROWTH, NAME_GROWTH};
use crate::ui::Ui;

/// How high one line of `style` is under the current text size.
pub fn line(ui: &Ui<'_>, style: TextStyle) -> f32 {
    ui.typesetter().scaled(style).line
}

/// How wide `text` is on one line, in whole DIPs, rounded up so the
/// rectangle it gets never cuts it off.
pub fn width(ui: &Ui<'_>, text: &str, style: TextStyle) -> Result<f32> {
    let layout = ui.typesetter().layout(text, style, Fit::FREE)?;
    Ok(layout.size().width.ceil())
}

/// How many lines `text` takes in `width`, at most `most`.
pub fn lines(ui: &Ui<'_>, text: &str, style: TextStyle, width: f32, most: u32) -> Result<u32> {
    let layout = ui
        .typesetter()
        .layout(text, style, Fit::lines(width, most))?;
    Ok(u32::try_from(layout.lines())
        .unwrap_or(most)
        .clamp(1, most.max(1)))
}

/// `style` for text that follows the text size setting up to `most`
/// times its usual size and no further.
pub fn grown(ui: &Ui<'_>, style: TextStyle, most: f32) -> TextStyle {
    let scale = ui.typesetter().text_scale();
    if scale <= most {
        return style;
    }
    style.resized(most / scale)
}

/// `style` for a name beside the picture or the figure it belongs to.
pub fn name(ui: &Ui<'_>, style: TextStyle) -> TextStyle {
    grown(ui, style, NAME_GROWTH)
}

/// `style` for what frames the content: labels, headers, dates.
pub fn frame(ui: &Ui<'_>, style: TextStyle) -> TextStyle {
    grown(ui, style, FRAME_GROWTH)
}

/// `style` for the few places where one line can never be higher than
/// `line_max`, such as the small notch.
pub fn capped(ui: &Ui<'_>, style: TextStyle, line_max: f32) -> TextStyle {
    grown(ui, style, line_max / style.line)
}

/// The first style of `styles` in which `text` fits on one line of
/// `width`, or the last one when none does. For a figure that is set as
/// large as its place allows: list the styles from large to small.
pub fn fitting<const N: usize>(
    ui: &Ui<'_>,
    text: &str,
    styles: [TextStyle; N],
    available: f32,
) -> Result<TextStyle> {
    let mut chosen = styles[N - 1];
    for style in styles {
        if width(ui, text, style)? <= available {
            chosen = style;
            break;
        }
    }
    Ok(chosen)
}
