//! The panel window, on a desktop of its own that nobody sees. The desktop
//! around it and the clock are made up; the window, its messages and what
//! Windows makes of them are real.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

mod content;
mod glass;
mod leaving;
mod pointer;
mod revealing;
mod support;
mod window;
