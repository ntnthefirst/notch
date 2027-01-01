//! The parts every page is built from.
//!
//! A page is drawn anew for every frame, by calling one method of [`Ui`]
//! per element. Each element draws itself and records what it is in the
//! [`Frame`]; pointer and keyboard are resolved against that record by
//! [`Interaction`], and come back to the page as an [`Action`]. The
//! [`Kit`] holds what outlives a frame. How a page puts these together is
//! described in `docs/ui-kit.md`.

mod button;
mod choice;
mod context;
mod field;
mod frame;
mod glass;
mod icon;
mod id;
mod image;
pub mod interaction;
mod kit;
mod label;
pub mod layout;
mod number;
mod progress;
mod row;
#[cfg(feature = "dev")]
pub mod scenes;
mod scroll;
mod scroll_area;
mod segmented;
mod slider;
mod status;
mod store;
mod switch;
mod tick;
mod tooltip;
mod visuals;

pub use button::{Button, Emphasis, icon_inset};
pub use context::{Env, Needs, Ui};
pub use field::{Field, Stroke, Tick, Ticks, Typed};
pub use frame::{Adding, Element, Frame, Role, Value};
pub use icon::Symbol;
pub use id::Id;
pub use image::{Image, Picture, Scaling};
pub use interaction::{Action, Event, Interaction, Key, Phase, Pointed, Pointing};
pub use kit::Kit;
pub use label::{Label, Tone};
pub use number::Rolling;
pub use row::{Row, RowSlots};
pub use scroll::Scroll;
pub use slider::Slider;
pub use status::{Mark, Status};
pub use switch::SWITCH;
pub use tick::TickBox;
pub use visuals::Levels;
