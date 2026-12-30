//! Icons of the family on the elements of the kit.

use super::Ui;
use super::label::Tone;
use crate::geometry::Rect;
use crate::icons::{self, Icon, Style};
use crate::render::{Canvas, Result};
use crate::theme::Color;

/// What a button around an icon shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// One icon, as an outline. A button that stays in shows the filled
    /// drawing while it is in.
    Icon(Icon),
    /// One icon in its filled drawing, whatever the button does: the
    /// controls of a player.
    Solid(Icon),
    /// Play, and pause while the button is in or shows its second form.
    /// The one changes into the other.
    PlayPause,
    /// An icon with a slash, such as a muted microphone. The slash is
    /// drawn on while the button goes in, and taken off when it comes out.
    Struck(Icon),
}

impl From<Icon> for Symbol {
    fn from(icon: Icon) -> Self {
        Self::Icon(icon)
    }
}

/// How opaque the outline and the filled drawing of an icon are on a
/// control that is `on` of the way in: the one makes way for the other.
fn styles(on: f32) -> [(Style, f32); 2] {
    let on = on.clamp(0.0, 1.0);
    [(Style::Outline, 1.0 - on), (Style::Filled, on)]
}

/// Draws `symbol` in the middle of `rect`, on a control that is `on` of
/// the way in.
pub(super) fn paint(
    canvas: &Canvas<'_>,
    symbol: Symbol,
    rect: Rect,
    color: Color,
    on: f32,
) -> Result<()> {
    match symbol {
        // Without a filled drawing there is nothing to change into, and
        // drawn once the icon does not dim on the way.
        Symbol::Icon(icon) if !icon.has_filled() => {
            icons::paint(canvas, icon, rect, color, Style::Outline)
        }
        Symbol::Icon(icon) => {
            for (style, share) in styles(on) {
                if share > 0.0 {
                    icons::paint(canvas, icon, rect, color.faded(share), style)?;
                }
            }
            Ok(())
        }
        Symbol::Solid(icon) => icons::paint(canvas, icon, rect, color, Style::Filled),
        Symbol::PlayPause => icons::paint_play_pause(canvas, rect, color, Style::Filled, on),
        Symbol::Struck(icon) => icons::paint_struck(canvas, icon, rect, color, Style::Outline, on),
    }
}

impl Ui<'_> {
    /// An icon that only informs, in the middle of `rect`: beside a label,
    /// in the free place of a row.
    pub fn icon(&self, rect: Rect, icon: Icon, style: Style, tone: Tone) -> Result<()> {
        let color = tone.color(self.env.palette);
        icons::paint(self.painter.canvas(), icon, rect, color, style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_alone_is_an_outline_that_fills_while_in() {
        assert_eq!(Symbol::from(Icon::Pin), Symbol::Icon(Icon::Pin));
        assert_eq!(styles(0.0), [(Style::Outline, 1.0), (Style::Filled, 0.0)]);
        assert_eq!(styles(1.0), [(Style::Outline, 0.0), (Style::Filled, 1.0)]);
    }

    #[test]
    fn on_the_way_in_the_two_drawings_add_up_to_one_icon() {
        for on in [-1.0, 0.25, 0.5, 0.9, 3.0] {
            let [(_, outline), (_, filled)] = styles(on);
            assert!((outline + filled - 1.0).abs() < 1e-6);
            assert!((0.0..=1.0).contains(&filled));
        }
    }
}
