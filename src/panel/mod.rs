//! The panel window: the shell that hangs from the top of the screen, how
//! it comes out and goes back, and what the pointer does on it.

mod backlog;
pub mod clock;
pub mod controller;
pub mod desk;
pub mod drops;
pub mod focus;
pub mod gesture;
pub mod glass;
pub mod handler;
pub mod hit;
pub mod host;
pub mod intents;
pub mod morph;
pub mod observer;
pub mod placement;
pub mod presenter;
#[cfg(feature = "dev")]
pub mod rig;
#[cfg(feature = "dev")]
pub mod scenes;
pub mod watch;

pub use drops::Drops;
pub use host::{Panel, mode_of, reveal_running};
pub use intents::{Intents, MediaIntent, PageIntent};
pub use observer::Observer;
