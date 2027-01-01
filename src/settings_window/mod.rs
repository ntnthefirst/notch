//! The settings window and the first run.
//!
//! All but the window itself is plain state, layout and actions. A
//! [`Screen`] is lent a [`Model`] to draw and to act on, and answers with
//! [`SettingsEffect`]s: data that says what to store or do. Nothing is
//! stored or switched by the screen.
//!
//! # For the app
//!
//! Open: keep one `Option<SettingsWindow>`. When it holds a window that
//! [`SettingsWindow::is_open`], call [`SettingsWindow::show`], which
//! brings it to the front. Otherwise make one with
//! [`SettingsWindow::create`] and show it, with `first_run` set while
//! `general.first_run_done` is false. The class name differs per profile.
//!
//! Feed: the window takes its own messages from the thread's message loop.
//! Call [`SettingsWindow::refresh`] when something it shows changes.
//!
//! Effects: give it a [`Delegate`]. [`apply::Backend`] does the work of
//! `model` and `carry` against [`apply::Ports`]; the delegate then acts on
//! [`apply::Outcome::handed`]: apply changed settings, clear the clipboard
//! history, reset the counters, put text on the clipboard. Closing and
//! pasting the window handles itself.
//!
//! AI tools: `model` is given `AiPart::view().tools`, and a handed link or
//! unlink goes to `AiPart::carry_out`, so that one thread writes those
//! files. Call [`AiPart::look`](crate::app::ai::AiPart::look) when the
//! window opens, and when the part has heard news, `refresh` the window
//! and [`SettingsWindow::say`] what `view().said` says. `carry` must not be called again
//! while it runs, so the delegate keeps its borrow of the backend short.
//!
//! The panel is to open on `settings.pages.opening()`, and focus sessions
//! are to follow `settings.focus`.

pub mod apply;
mod block;
mod column;
mod effect;
mod fields;
mod first_run;
mod first_run_art;
mod model;
#[cfg(feature = "dev")]
pub mod scenes;
mod screen;
mod sections;
mod state;
mod title_bar;
mod window;

pub use effect::{SettingsEffect, WindowAct};
pub use first_run::STEPS;
pub use model::{CalendarEntry, LangChoice, Model, ToolState};
pub use screen::Screen;
pub use sections::Section;
pub use title_bar::Stance;
pub use window::{Delegate, SettingsWindow};
