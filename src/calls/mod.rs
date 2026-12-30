//! Calls: is one going on, in which app, since when, and is the camera on.
//!
//! Pure, except for [`port`]: there the host reads who uses the microphone
//! and the camera and lists the open windows, and it passes both in. How long a call lasts and when it
//! counts as over is for whoever keeps the call on screen.

mod apps;
pub mod detect;
pub mod mirror;
pub mod port;
pub mod usage;
pub mod window;

pub use apps::CallApp;
pub use detect::{Call, detect, observe};
pub use usage::{AppRef, Device, Usage};
pub use window::{NotRaised, OpenWindow, WindowId};
