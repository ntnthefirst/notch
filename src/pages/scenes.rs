//! The pages as scenes for the dev renderer, and what a scene or a test
//! of a page is made with: a [`World`] of sample data, a [`Stage`] with
//! the open panel on an image, and for tests a bench to click and type
//! on, and a review that every page has to pass.

#[cfg(test)]
pub mod bench;
mod calendar;
mod calls;
mod focus;
mod home;
pub mod media;
pub mod notifications;
mod panel;
mod player;
#[cfg(test)]
pub mod review;
mod small;
mod stage;
mod stand_in;
mod tray;
pub mod tray_world;
mod widgets;
pub mod world;

use crate::dev::scenes::{Axes, Scene};

pub use stage::{OPEN, Stage};
pub use stand_in::shelf;
pub use tray_world::TrayWorld;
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
    Scene::new("home-job", OPEN, Axes::LANG, home::job),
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
    Scene::new("calendar", OPEN, Axes::LANG, calendar::usual),
    Scene::new(
        "calendar-unfolding-early",
        OPEN,
        Axes::NONE,
        calendar::early,
    ),
    Scene::new(
        "calendar-unfolding-halfway",
        OPEN,
        Axes::NONE,
        calendar::halfway,
    ),
    Scene::new("calendar-unfolding-late", OPEN, Axes::NONE, calendar::late),
    Scene::new("calendar-month", OPEN, Axes::LANG, calendar::month),
    Scene::new("calendar-sliding", OPEN, Axes::NONE, calendar::sliding),
    Scene::new("calendar-typing", OPEN, Axes::LANG, calendar::typing),
    Scene::new(
        "calendar-typing-in-month",
        OPEN,
        Axes::LANG,
        calendar::typing_in_month,
    ),
    Scene::new("calendar-event", OPEN, Axes::LANG, calendar::event),
    Scene::new("calendar-meeting", OPEN, Axes::LANG, calendar::meeting),
    Scene::new("calendar-deleted", OPEN, Axes::LANG, calendar::deleted),
    Scene::new("calendar-nothing", OPEN, Axes::LANG, calendar::nothing),
    Scene::new("calendar-waiting", OPEN, Axes::LANG, calendar::waiting),
    Scene::new("calendar-failing", OPEN, Axes::LANG, calendar::failing),
    Scene::new("calendar-busy", OPEN, Axes::LANG, calendar::busy),
    Scene::new("calendar-text-150", OPEN, Axes::LANG, calendar::text_150),
    Scene::new("calendar-text-225", OPEN, Axes::LANG, calendar::text_225),
    Scene::new("calendar-contrast", OPEN, Axes::LANG, calendar::contrast),
    Scene::new(
        "calendar-contrast-light",
        OPEN,
        Axes::LANG,
        calendar::contrast_light,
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
    Scene::new("tray", OPEN, Axes::LANG, tray::usual),
    Scene::new("tray-few", OPEN, Axes::LANG, tray::few),
    Scene::new("tray-empty", OPEN, Axes::LANG, tray::empty),
    Scene::new("tray-failed", OPEN, Axes::LANG, tray::failed),
    Scene::new("tray-busy", OPEN, Axes::LANG, tray::busy),
    Scene::new("tray-preview", OPEN, Axes::LANG, tray::preview),
    Scene::new("tray-targets", OPEN, Axes::LANG, tray::targets),
    Scene::new("tray-target-over", OPEN, Axes::LANG, tray::target_over),
    Scene::new("tray-convert", OPEN, Axes::LANG, tray::convert),
    Scene::new("tray-converting", OPEN, Axes::LANG, tray::converting),
    Scene::new("tray-convert-busy", OPEN, Axes::LANG, tray::convert_busy),
    Scene::new("tray-phone-folders", OPEN, Axes::LANG, tray::phone_folders),
    Scene::new("tray-converted", OPEN, Axes::LANG, tray::converted),
    Scene::new(
        "tray-convert-failed",
        OPEN,
        Axes::LANG,
        tray::convert_failed,
    ),
    Scene::new(
        "tray-convert-lacking",
        OPEN,
        Axes::LANG,
        tray::convert_lacking,
    ),
    Scene::new("tray-phone-ended", OPEN, Axes::LANG, tray::phone_ended),
    Scene::new("tray-phone", OPEN, Axes::LANG, tray::phone),
    Scene::new("tray-phone-waiting", OPEN, Axes::LANG, tray::phone_waiting),
    Scene::new("tray-phone-failed", OPEN, Axes::LANG, tray::phone_failed),
    Scene::new("tray-text-150", OPEN, Axes::LANG, tray::text_150),
    Scene::new("tray-text-225", OPEN, Axes::LANG, tray::text_225),
    Scene::new(
        "tray-convert-text-225",
        OPEN,
        Axes::LANG,
        tray::convert_text_225,
    ),
    Scene::new(
        "tray-phone-text-225",
        OPEN,
        Axes::LANG,
        tray::phone_text_225,
    ),
    Scene::new("tray-contrast", OPEN, Axes::LANG, tray::contrast),
    Scene::new(
        "tray-contrast-light",
        OPEN,
        Axes::LANG,
        tray::contrast_light,
    ),
    Scene::new("calls", OPEN, Axes::LANG, calls::usual),
    Scene::new("calls-none", OPEN, Axes::LANG, calls::none),
    Scene::new("calls-mirror", OPEN, Axes::LANG, calls::mirror),
    Scene::new("calls-no-camera", OPEN, Axes::LANG, calls::no_camera),
    Scene::new("calls-failed", OPEN, Axes::LANG, calls::failed),
    Scene::new("calls-unread", OPEN, Axes::LANG, calls::unread),
    Scene::new("calls-long", OPEN, Axes::LANG, calls::long),
    Scene::new("calls-text-150", OPEN, Axes::LANG, calls::text_150),
    Scene::new("calls-text-225", OPEN, Axes::LANG, calls::text_225),
    Scene::new("calls-contrast", OPEN, Axes::LANG, calls::contrast),
    Scene::new("notifications", OPEN, Axes::LANG, notifications::usual),
    Scene::new("notifications-busy", OPEN, Axes::LANG, notifications::busy),
    Scene::new(
        "notifications-empty",
        OPEN,
        Axes::LANG,
        notifications::empty,
    ),
    Scene::new("notifications-ask", OPEN, Axes::LANG, notifications::ask),
    Scene::new(
        "notifications-denied",
        OPEN,
        Axes::LANG,
        notifications::denied,
    ),
    Scene::new(
        "notifications-loading",
        OPEN,
        Axes::LANG,
        notifications::loading,
    ),
    Scene::new(
        "notifications-hidden",
        OPEN,
        Axes::LANG,
        notifications::hidden,
    ),
    Scene::new(
        "notifications-muted",
        OPEN,
        Axes::LANG,
        notifications::muted,
    ),
    Scene::new(
        "notifications-failed",
        OPEN,
        Axes::LANG,
        notifications::failed,
    ),
    Scene::new(
        "notifications-text-150",
        OPEN,
        Axes::LANG,
        notifications::text_150,
    ),
    Scene::new(
        "notifications-text-225",
        OPEN,
        Axes::LANG,
        notifications::text_225,
    ),
    Scene::new(
        "notifications-contrast",
        OPEN,
        Axes::LANG,
        notifications::contrast,
    ),
    Scene::new("widgets", OPEN, Axes::LANG, widgets::usual),
    Scene::new("widgets-second", OPEN, Axes::LANG, widgets::second),
    Scene::new("widgets-own", OPEN, Axes::LANG, widgets::own),
    Scene::new("widgets-failed", OPEN, Axes::LANG, widgets::failed),
    Scene::new("widgets-broken", OPEN, Axes::LANG, widgets::broken),
    Scene::new("widgets-waiting", OPEN, Axes::LANG, widgets::waiting),
    Scene::new("widgets-empty", OPEN, Axes::LANG, widgets::empty),
    Scene::new("widgets-gallery", OPEN, Axes::LANG, widgets::gallery),
    Scene::new(
        "widgets-gallery-empty",
        OPEN,
        Axes::LANG,
        widgets::gallery_empty,
    ),
    Scene::new(
        "widgets-gallery-225",
        OPEN,
        Axes::LANG,
        widgets::gallery_large,
    ),
    Scene::new("widgets-form", OPEN, Axes::LANG, widgets::form),
    Scene::new("widgets-form-225", OPEN, Axes::LANG, widgets::form_large),
    Scene::new("widgets-text-150", OPEN, Axes::LANG, widgets::text_150),
    Scene::new("widgets-text-225", OPEN, Axes::LANG, widgets::text_225),
    Scene::new("widgets-contrast", OPEN, Axes::LANG, widgets::contrast),
    Scene::new(
        "widgets-contrast-light",
        OPEN,
        Axes::LANG,
        widgets::contrast_light,
    ),
    Scene::new("focus", OPEN, Axes::LANG, focus::usual),
    Scene::new("focus-idle", OPEN, Axes::LANG, focus::idle),
    Scene::new("focus-paused", OPEN, Axes::LANG, focus::paused),
    Scene::new("focus-nudge", OPEN, Axes::LANG, focus::nudge),
    Scene::new("focus-summary", OPEN, Axes::LANG, focus::summary),
    Scene::new("focus-system", OPEN, Axes::LANG, focus::system),
    Scene::new("focus-system-empty", OPEN, Axes::LANG, focus::system_empty),
    Scene::new(
        "focus-system-loading",
        OPEN,
        Axes::LANG,
        focus::system_loading,
    ),
    Scene::new(
        "focus-system-failed",
        OPEN,
        Axes::LANG,
        focus::system_failed,
    ),
    Scene::new("focus-system-long", OPEN, Axes::LANG, focus::system_long),
    Scene::new("focus-text-150", OPEN, Axes::LANG, focus::text_150),
    Scene::new("focus-text-225", OPEN, Axes::LANG, focus::text_225),
    Scene::new(
        "focus-system-text-150",
        OPEN,
        Axes::LANG,
        focus::system_text_150,
    ),
    Scene::new(
        "focus-system-text-225",
        OPEN,
        Axes::LANG,
        focus::system_text_225,
    ),
    Scene::new("focus-contrast", OPEN, Axes::LANG, focus::contrast),
    Scene::new(
        "focus-system-contrast",
        OPEN,
        Axes::LANG,
        focus::system_contrast,
    ),
];
