//! The title bar of the window: the mark and the name of the app, and the
//! buttons of Windows at their own place and size.
//!
//! The app only draws it and says what lies where. Dragging, resizing and
//! snapping stay with Windows, which asks [`part`] what the pointer is on.

mod glyph;
mod mark;
#[cfg(test)]
mod tests;

use self::glyph::Glyph;
use super::effect::{SettingsEffect, WindowAct};
use crate::geometry::{Point, Rect, Size};
use crate::pages::text;
use crate::platform::app_window::Part;
use crate::platform::px::{PxPoint, PxSize};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::title_bar::{
    BUTTON, CLOSE, CLOSE_PRESSED, EDGE, EDGE_CORNER, EDGE_OVER_BUTTONS, HEIGHT, MARK, MARK_GAP,
    MARK_LEFT, NAME_LINE, ON_CLOSE,
};
use crate::theme::typography::BODY;
use crate::theme::{Color, Palette};
use crate::ui::layout::snap_rect;
use crate::ui::{Id, Label, Levels, Role, Tone, Ui};

const MINIMIZE: Id = Id::new("bar.minimize");
const MAXIMIZE: Id = Id::new("bar.maximize");
const CLOSING: Id = Id::new("bar.close");
const NAME: Id = Id::new("bar.name");

/// The name of the app, the same in every language.
const APP: &str = "Notch";

/// How the window stands on the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stance {
    /// It is the window in use; otherwise its title bar is dimmed.
    pub active: bool,
    pub maximized: bool,
}

impl Default for Stance {
    fn default() -> Self {
        Self {
            active: true,
            maximized: false,
        }
    }
}

/// Where the buttons are in a window of this width, from left to right.
fn buttons(width: f32, scale: f32) -> [Rect; 3] {
    [3.0, 2.0, 1.0].map(|from_right| {
        let left = width - from_right * BUTTON;
        snap_rect(Rect::new(left, 0.0, BUTTON, HEIGHT), scale)
    })
}

/// What lies at the pixel `at` of a window whose inside is `size` pixels.
pub(super) fn part(at: PxPoint, size: PxSize, scale: f32, maximized: bool) -> Part {
    let point = Point::new(at.x as f32 / scale, at.y as f32 / scale);
    let width = size.width as f32 / scale;
    let inside = Rect::new(0.0, 0.0, width, size.height as f32 / scale);
    if !inside.contains(point) {
        return Part::Inside;
    }
    let button = buttons(width, scale)
        .iter()
        .position(|button| button.contains(point));
    // A maximised window cannot be resized: there the buttons reach into
    // the corner of the screen, where they cannot be missed.
    if !maximized {
        let edge = if button.is_some() {
            EDGE_OVER_BUTTONS
        } else {
            EDGE
        };
        if point.y < edge {
            return if point.x < EDGE_CORNER {
                Part::TopLeft
            } else if point.x >= width - EDGE_CORNER {
                Part::TopRight
            } else {
                Part::Top
            };
        }
    }
    match button {
        Some(0) => Part::Minimize,
        Some(1) => Part::Maximize,
        Some(_) => Part::Close,
        None if point.y < HEIGHT => Part::Caption,
        None => Part::Inside,
    }
}

/// What a click on the button `id` asks for, when it is one of these.
pub(super) fn pressed(id: Id) -> Option<SettingsEffect> {
    match id {
        MINIMIZE => Some(SettingsEffect::Window(WindowAct::Minimize)),
        MAXIMIZE => Some(SettingsEffect::Window(WindowAct::Maximize)),
        CLOSING => Some(SettingsEffect::Close),
        _ => None,
    }
}

/// Draws the bar along the top of `whole`, with `room` for the mark and the
/// name.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    whole: Rect,
    room: f32,
    stance: Stance,
    lang: Lang,
) -> Result<()> {
    heading(ui, room, stance)?;
    let (larger, name) = if stance.maximized {
        (Glyph::Restore, Text::BarRestore)
    } else {
        (Glyph::Maximize, Text::BarMaximize)
    };
    let scale = ui.env().scale;
    let all = [
        (MINIMIZE, Glyph::Minimize, Text::BarMinimize),
        (MAXIMIZE, larger, name),
        (CLOSING, Glyph::Close, Text::BarClose),
    ];
    for ((id, glyph, name), rect) in all.into_iter().zip(buttons(whole.width(), scale)) {
        ui.record(id, Role::Button, rect)
            .name(name.get(lang))
            .aside();
        let levels = ui.levels(id, false);
        let coat = coat(ui.palette(), id == CLOSING, stance, &levels);
        ui.painter().fill_rect(rect, coat.fill);
        glyph::draw(ui, glyph, rect, coat.ink)?;
    }
    Ok(())
}

/// The mark and the name of the app at the start of the bar.
fn heading(ui: &mut Ui<'_>, room: f32, stance: Stance) -> Result<()> {
    let tone = if stance.active {
        Tone::Primary
    } else {
        Tone::Disabled
    };
    let bar = Rect::new(MARK_LEFT, 0.0, (room - MARK_LEFT).max(0.0), HEIGHT);
    let (side, rest) = bar.split_left(MARK, MARK_GAP);
    let place = ui.snap_rect(side.centered(Size::new(MARK, MARK)));
    mark::draw(ui, place, tone.color(ui.palette()))?;
    let style = text::capped(ui, BODY.strong(), NAME_LINE);
    let label = Label::new(APP).style(style).tone(tone).id(NAME);
    ui.label(rest, label).map(drop)
}

/// The colours of a button in one moment.
struct Coat {
    fill: Color,
    ink: Color,
}

fn coat(palette: &Palette, closes: bool, stance: Stance, levels: &Levels) -> Coat {
    let rest = if stance.active {
        palette.text
    } else {
        palette.text_disabled
    };
    // A contrast theme has one pair of colours for what is being used.
    let (hover, held, ink) = match palette.ink_active {
        Some(ink) => (palette.fill_hover, palette.fill_pressed, ink),
        None if closes => (CLOSE, CLOSE_PRESSED, ON_CLOSE),
        None => (palette.fill_hover, palette.fill_pressed, palette.text),
    };
    let fill = hover.alpha(0.0).mix(hover, levels.hover);
    Coat {
        fill: fill.mix(held, levels.press),
        ink: rest.mix(ink, levels.active()),
    }
}
