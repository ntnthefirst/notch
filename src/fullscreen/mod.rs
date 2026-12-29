//! Knows when something is full-screen on the monitor of the panel, so
//! the panel can stay out of the way of a video, a game or a slide show.
//!
//! [`decide`] judges a [`Snapshot`] of plain values: the window in front,
//! the window that filled the monitor before, the monitor of the panel and
//! what Windows says the user is doing. [`Watcher`] takes a snapshot when
//! Windows says something changed and reports when full-screen starts and
//! ends. Nothing is asked on a timer. Windows says so in three ways, all
//! documented:
//!
//! - another window came to the front, through a window event hook that
//!   runs in this process and puts nothing into other programs;
//! - the shell saw a full-screen app come or go, which it tells to
//!   windows that registered as an app bar. The registration claims no
//!   room on screen;
//! - the layout of the monitors changed.
//!
//! The shell does not promise its notice for every monitor, so a window
//! that turns full-screen without coming to the front, away from the main
//! monitor, can go unseen until the next change. [`Watcher::refresh`]
//! looks again at once; the panel calls it at the moment it is about to
//! come out.
//!
//! Rectangles are compared to the pixel, which holds when the process is
//! aware of the scale of each monitor.
//!
//! # Screen sharing
//!
//! Whether the screen is being shared or recorded is not exposed. Windows
//! has no documented way for a program to learn that another program
//! captures the screen: a program can keep its own windows out of a
//! capture, but it is not told when one runs. The closest documented
//! signal is the presentation setting of Windows, which is reported as
//! [`Reason::Presentation`].
//!
//! Windows itself sits behind [`Screen`]. A test profile gets the fake,
//! which listens to nothing and sees no window of the user.

mod decide;
#[cfg(any(test, feature = "dev"))]
pub mod fake;
pub mod snapshot;
mod system;
mod watcher;

pub use decide::{Decision, Reason, Verdict, decide};
pub use snapshot::{Owner, Rect, Snapshot, UserState, Window, WindowId};
pub use system::SystemScreen;
pub use watcher::{Change, Watcher};

/// Which of the notices of Windows are coming in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sources {
    /// Another window came to the front.
    pub foreground: bool,
    /// The shell saw a full-screen app come or go.
    pub shell: bool,
}

/// What the watcher needs from Windows.
pub trait Screen {
    /// Asks Windows to tell the service window when another window comes
    /// to the front and when the shell sees a full-screen app come or go.
    fn listen(&mut self) -> Sources;
    /// Asks the shell again, after Explorer made a new taskbar and with
    /// that forgot the first request.
    fn renew(&mut self) -> Sources;
    /// The window in front, if there is one.
    fn foreground(&self) -> Option<Window>;
    /// A window seen earlier as it is now, if it still exists.
    fn window(&self, id: WindowId) -> Option<Window>;
    fn user_state(&self) -> UserState;
}
