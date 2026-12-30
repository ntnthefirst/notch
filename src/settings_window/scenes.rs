//! Every section and every screen of the first run, drawn off screen.

mod stage;
#[cfg(test)]
mod tests;

use windows::core::Result;

use self::stage::{Look, Stage};
use super::Section;
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::Size;
use crate::render::Canvas;
use crate::theme::settings_window::{DEFAULT_SIZE, MIN_SIZE};

/// Room to see a long section whole.
const TALL: Size = Size::new(DEFAULT_SIZE.width, 1160.0);

fn draw(canvas: &Canvas<'_>, variant: &Variant, look: Look) -> Result<()> {
    Stage::for_look(look, variant.lang)?.draw_on(canvas, variant.scale.factor())
}

macro_rules! scenes {
    ($($name:literal, $size:expr, $look:expr;)*) => {
        &[$(Scene::new($name, $size, Axes::LANG, |canvas, variant| {
            draw(canvas, variant, $look)
        })),*]
    };
}

pub const SCENES: &[Scene] = scenes![
    "settings-general", TALL, Look::of(Section::General);
    "settings-appearance", DEFAULT_SIZE, Look::of(Section::Appearance);
    "settings-pages", TALL, Look::of(Section::Pages);
    "settings-calendar", TALL, Look::of(Section::Calendar);
    "settings-calendar-edit", TALL, Look::of(Section::Calendar).editing();
    "settings-calendar-remove", TALL, Look::of(Section::Calendar).removing();
    "settings-notifications", DEFAULT_SIZE, Look::of(Section::Notifications);
    "settings-focus", TALL, Look::of(Section::Focus);
    "settings-ai", DEFAULT_SIZE, Look::of(Section::Ai);
    "settings-privacy", TALL, Look::of(Section::Privacy);
    "settings-privacy-sure", TALL, Look::of(Section::Privacy).clearing();
    "settings-about", DEFAULT_SIZE, Look::of(Section::About);
    "settings-empty", DEFAULT_SIZE, Look::of(Section::Calendar).bare();
    "settings-problem", DEFAULT_SIZE, Look::of(Section::General).troubled();
    "settings-long", TALL, Look::of(Section::Calendar).long();
    "settings-small", MIN_SIZE, Look::of(Section::General);
    "settings-small-text225", MIN_SIZE, Look::of(Section::Pages).text(2.25);
    "settings-general-text150", DEFAULT_SIZE, Look::of(Section::General).text(1.5);
    "settings-calendar-text225", TALL, Look::of(Section::Calendar).text(2.25);
    "settings-contrast-night", DEFAULT_SIZE, Look::of(Section::Pages).night();
    "settings-contrast-desert", DEFAULT_SIZE, Look::of(Section::General).desert();
    "first-run-open", DEFAULT_SIZE, Look::first_run(0);
    "first-run-start", DEFAULT_SIZE, Look::first_run(1);
    "first-run-pages", TALL, Look::first_run(2);
    "first-run-pages-text225", MIN_SIZE, Look::first_run(2).text(2.25);
    "first-run-contrast", DEFAULT_SIZE, Look::first_run(1).night();
];
