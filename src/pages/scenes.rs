//! The pages as scenes for the dev renderer, and what a scene or a test
//! of a page is made with: a [`World`] of sample data, a [`Stage`] with
//! the open panel on an image, and for tests a bench to click and type
//! on, and a review that every page has to pass.

pub mod ai;
pub mod bar;
#[cfg(test)]
pub mod bench;
mod calendar;
mod calls;
mod clip_world;
mod clipboard;
mod focus;
mod home;
pub mod light;
mod list;
pub mod mail;
pub mod mail_world;
pub mod media;
mod notes;
pub mod notes_world;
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

pub use clip_world::ClipWorld;
#[cfg(test)]
pub(super) use home::{THIRDS, filled};
pub use list::SCENES;
pub use mail_world::MailWorld;
pub use notes_world::NotesWorld;
pub use stage::{OPEN, Stage};
pub use stand_in::shelf;
pub use tray_world::TrayWorld;
pub use world::{Calendars, World};
