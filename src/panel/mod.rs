//! The panel window: the shell that hangs from the top of the screen, how
//! it comes out and goes back, and what the pointer does on it.

mod backlog;
pub mod clock;
pub mod content;
pub mod controller;
pub mod desk;
pub mod drops;
pub mod focus;
mod frames;
pub mod gesture;
pub mod glass;
pub mod handler;
pub mod hit;
pub mod host;
mod input;
mod keys;
pub mod morph;
pub mod observer;
pub mod placement;
pub mod presenter;
pub mod remote;
#[cfg(feature = "dev")]
pub mod rig;
#[cfg(feature = "dev")]
pub mod scenes;
pub mod watch;

pub use content::{Content, Scene, View};
pub use drops::Drops;
pub use host::{Panel, mode_of, reveal_running};
pub use observer::Observer;
pub use remote::Remote;
