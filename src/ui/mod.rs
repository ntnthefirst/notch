//! The parts every page is built from.

mod frame;
mod id;
pub mod interaction;
pub mod layout;

pub use frame::{Adding, Element, Frame, Role, Value};
pub use id::Id;
pub use interaction::{Action, Event, Interaction, Key, Phase, Pointing};
