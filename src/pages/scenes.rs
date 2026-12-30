//! The pages as scenes for the dev renderer, and what a scene or a test
//! of a page is made with: a [`World`] of sample data, a [`Stage`] with
//! the open panel on an image, and for tests a bench to click and type
//! on, and a review that every page has to pass.

#[cfg(test)]
pub mod bench;
mod home;
pub mod media;
mod panel;
mod player;
#[cfg(test)]
pub mod review;
mod small;
mod stage;
mod stand_in;
pub mod world;

use crate::dev::scenes::{Axes, Scene};

pub use stage::{OPEN, Stage};
pub use stand_in::shelf;
pub use world::{Calendars, World};

pub const SCENES: &[Scene] = &[
    Scene::new("small-notch", small::SIZE, Axes::LANG, small::states_sheet),
    Scene::new(
        "small-notch-large-text",
        small::SIZE,
        Axes::LANG,
        small::large_text,
    ),
    Scene::new("panel-switcher", OPEN, Axes::LANG, panel::switcher),
    Scene::new("panel-sliding", OPEN, Axes::LANG, panel::sliding),
    Scene::new(
        "panel-growing-early",
        OPEN,
        Axes::NONE,
        panel::growing_early,
    ),
    Scene::new("panel-growing-late", OPEN, Axes::NONE, panel::growing_late),
    Scene::new("home", OPEN, Axes::LANG, home::usual),
    Scene::new("home-alone", OPEN, Axes::LANG, home::alone),
    Scene::new("home-meeting", OPEN, Axes::LANG, home::meeting),
    Scene::new("home-call", OPEN, Axes::LANG, home::call),
    Scene::new("home-focus", OPEN, Axes::LANG, home::focus),
    Scene::new("home-quiet", OPEN, Axes::LANG, home::quiet),
    Scene::new(
        "home-nothing-planned",
        OPEN,
        Axes::LANG,
        home::nothing_planned,
    ),
    Scene::new("home-long", OPEN, Axes::LANG, home::long),
    Scene::new("home-text-150", OPEN, Axes::LANG, home::text_150),
    Scene::new("home-text-225", OPEN, Axes::LANG, home::text_225),
    Scene::new("home-contrast", OPEN, Axes::LANG, home::contrast),
    Scene::new(
        "home-contrast-light",
        OPEN,
        Axes::LANG,
        home::contrast_light,
    ),
    Scene::new("media", OPEN, Axes::LANG, media::usual),
    Scene::new("media-all-controls", OPEN, Axes::LANG, media::all_controls),
    Scene::new("media-browser", OPEN, Axes::LANG, media::in_browser),
    Scene::new("media-live", OPEN, Axes::LANG, media::watching),
    Scene::new("media-trouble", OPEN, Axes::LANG, media::failing),
    Scene::new("media-unseen", OPEN, Axes::LANG, media::unseen),
    Scene::new("media-little", OPEN, Axes::LANG, media::sparse),
    Scene::new("media-nothing", OPEN, Axes::LANG, media::nothing),
    Scene::new("media-waiting", OPEN, Axes::LANG, media::waiting),
    Scene::new("media-long", OPEN, Axes::LANG, media::long),
    Scene::new("media-text-150", OPEN, Axes::LANG, media::text_150),
    Scene::new("media-text-225", OPEN, Axes::LANG, media::text_225),
    Scene::new("media-contrast", OPEN, Axes::LANG, media::contrast),
    Scene::new(
        "media-contrast-light",
        OPEN,
        Axes::LANG,
        media::contrast_light,
    ),
];
