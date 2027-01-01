//! The small notch and every page in the light look: the scenes of the dark
//! one, with a world in other colours.

use super::world::wearing;
use super::{
    OPEN, ai, bar, calendar, calls, clipboard, focus, home, media, notes, notifications, small,
    tray, widgets,
};
use crate::dev::scenes::{Axes, Scale, Scene};
use crate::theme::palette::LIGHT;

/// The usual scale, and the one on which every pixel shows.
const SCALES: &[Scale] = &[Scale::Percent100, Scale::Percent200];

macro_rules! light {
    ($($name:literal, $size:expr, $draw:path;)*) => {
        &[$(
            Scene::new($name, $size, Axes::NONE, |canvas, variant| {
                wearing(LIGHT, || $draw(canvas, variant))
            })
            .at_scales(SCALES),
        )*]
    };
}

pub const SCENES: &[Scene] = light! {
    "light-small", small::SIZE, small::states_sheet;
    "light-small-smart", small::SMART_SIZE, small::smart_sheet;
    "light-home", OPEN, home::usual;
    "light-home-clock", OPEN, home::fixed_clock;
    "light-home-lists", OPEN, home::fixed_lists;
    "light-calendar", OPEN, calendar::usual;
    "light-calendar-month", OPEN, calendar::month;
    "light-calendar-typing", OPEN, calendar::typing;
    "light-media", OPEN, media::usual;
    "light-media-controls", OPEN, media::all_controls;
    "light-tray", OPEN, tray::usual;
    "light-tray-targets", OPEN, tray::target_over;
    "light-tray-phone", OPEN, tray::phone;
    "light-clipboard", OPEN, clipboard::usual;
    "light-clipboard-colour", OPEN, clipboard::colour;
    "light-calls", OPEN, calls::usual;
    "light-notifications", OPEN, notifications::usual;
    "light-widgets", OPEN, widgets::usual;
    "light-widgets-gallery", OPEN, widgets::gallery;
    "light-focus", OPEN, focus::usual;
    "light-focus-system", OPEN, focus::system;
    "light-ai", OPEN, ai::usual;
    "light-ai-question", OPEN, ai::question;
    "light-notes", OPEN, notes::usual;
    "light-bar", OPEN, bar::hovered;
    "light-bar-blue", OPEN, bar::blue;
    "light-bar-glass", OPEN, bar::glass;
    "light-bar-pinned", OPEN, bar::pinned;
};
