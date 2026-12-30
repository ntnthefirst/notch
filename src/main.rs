//! Notch: a light panel at the top edge of the screen.

// A panel has no console; without this Windows would open one at start.
#![windows_subsystem = "windows"]

fn main() {
    notch::platform::process::leave(notch::app::main())
}
