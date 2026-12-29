//! The panel window: the shell that hangs from the top of the screen, how
//! it comes out and goes back, and what the pointer does on it.

pub mod clock;
pub mod controller;
pub mod desk;
pub mod focus;
pub mod gesture;
pub mod hit;
pub mod intents;
pub mod morph;
pub mod placement;
pub mod presenter;
pub mod watch;

pub use intents::{Intents, MediaIntent, PageIntent};
