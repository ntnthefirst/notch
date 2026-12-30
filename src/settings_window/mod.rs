//! The settings window and the first run.
//!
//! Everything here but [`window`] is plain state, layout and actions. A
//! [`Screen`] is lent a [`Model`] to draw and to act on, and answers with
//! [`SettingsEffect`]s: data that says what to store or do. Nothing is
//! stored or switched by the window itself.

pub mod apply;
mod block;
mod column;
mod effect;
mod fields;
mod first_run;
mod model;
#[cfg(feature = "dev")]
pub mod scenes;
mod screen;
mod sections;
mod state;

pub use effect::SettingsEffect;
pub use first_run::STEPS;
pub use model::{CalendarEntry, LangChoice, Model, ToolState};
pub use screen::Screen;
pub use sections::Section;
