//! The running app with all its parts tied together, on a desktop of its
//! own that nobody sees. The profile is a test profile: the tray, the
//! shortcuts and the screen are the fakes, the desktop and the clock are
//! made up. The windows, their messages and the pipe are real.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in these files belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

mod accessibility;
mod ai;
mod appearing;
mod asks;
mod calls;
mod clipboard;
mod corner;
mod drops;
mod files;
mod focus;
mod glass;
mod home;
mod language;
mod leaving;
mod mail;
mod notes;
mod notifications;
mod offers;
mod pages;
mod parts;
mod reader_fields;
mod relevant;
mod reminders;
mod requests;
mod settings;
mod smart;
mod support;
mod tray;
mod trouble;
mod updates;
mod widgets;
