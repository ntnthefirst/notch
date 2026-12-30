//! The parts that tie the app into Windows: the service window, the tray
//! icon, the global shortcuts, the full-screen watch, the watch on the
//! window in front and the clipboard history, and the choice of the ports
//! behind all of them. Everything here runs on a hidden desktop and is
//! driven by window messages; the system itself is stood in for by the
//! fakes a test profile gets.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in these files belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

#[path = "system/clipboard.rs"]
mod clipboard;
#[path = "system/every_port.rs"]
mod every_port;
#[path = "system/foreground.rs"]
mod foreground;
#[path = "system/fullscreen.rs"]
mod fullscreen;
#[path = "system/hotkeys.rs"]
mod hotkeys;
#[path = "system/ports.rs"]
mod ports;
#[path = "system/service_window.rs"]
mod service_window;
#[path = "system/support.rs"]
mod support;
#[path = "system/tray.rs"]
mod tray;
