//! The icon in the notification area and its menu.
//!
//! [`TrayIcon`] puts the icon there and keeps it there: Explorer forgets
//! every icon when it restarts, and says so with a broadcast. It keeps the
//! picture, the mark of the logo, in the ink that shows on the taskbar,
//! and turns a click or a choice from the menu into a [`Command`].
//!
//! The notification area itself sits behind [`Tray`]. A test profile gets
//! the fake, so no test ever puts an icon in the taskbar of the user.

mod controller;
#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod menu;
mod notify;
mod system;
pub mod taskbar;

pub use controller::TrayIcon;
pub use menu::{Command, Entry, Menu, tooltip};
pub use notify::Anchor;
pub use system::ShellTray;
pub use taskbar::Taskbar;

/// How the icon looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// The taskbar the picture has to stand out on.
    pub taskbar: Taskbar,
    pub tooltip: &'static str,
}

/// The notification area did not take the icon, or no longer has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// The notification area of the taskbar, as far as the app uses it.
pub trait Tray {
    /// What the taskbar looks like now.
    fn taskbar(&self) -> Taskbar;
    /// Puts the icon in the notification area. When it is there already,
    /// it is brought up to date instead.
    fn add(&mut self, look: &Look) -> Result<(), Unavailable>;
    /// Changes the icon that is there.
    fn update(&mut self, look: &Look) -> Result<(), Unavailable>;
    /// Takes the icon away. Fine when it is not there.
    fn remove(&mut self);
    /// Opens the menu at a place on screen and waits until the user picks
    /// a command or dismisses the menu. Windows keeps delivering messages
    /// in the meantime.
    fn choose(&mut self, menu: &Menu, at: Anchor) -> Option<Command>;
}
