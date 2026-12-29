//! Calls: is one going on, in which app, since when, and is the camera on.
//!
//! Pure: the host reads who uses the microphone and the camera, lists the
//! open windows, and passes both in. How long a call lasts and when it
//! counts as over is for whoever keeps the call on screen.

mod apps;
pub mod detect;
pub mod usage;
pub mod window;

pub use apps::CallApp;
pub use detect::{Call, detect, observe};
pub use usage::{AppRef, Device, Usage};
pub use window::{OpenWindow, WindowId};
