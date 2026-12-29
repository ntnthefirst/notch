//! The window in front: whose it is, and when another takes its place.
//!
//! A [`Watcher`] hears of every change from the service window, where the
//! one window event hook of the app reports; see [`super::win_event`].
//! Nothing here sets a hook of its own, and nothing polls.
//!
//! The windows of this app never count as the window in front: while the
//! notch has the focus for typing, the app the user came from stays the
//! one that offers and quick actions are about.
//!
//! [`selected_files`] reads what is selected in an Explorer window, and
//! only when it is called.

mod selection;

pub use selection::selected_files;

use std::ffi::c_void;

use windows::Win32::Foundation::HWND;

use super::service_window::{ServiceWindow, Subscription, message};
use super::window_facts;
use super::windows_list::{class, program_name};

/// A window of another program that is in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontWindow {
    pub window: HWND,
    /// The file name of its program, such as `chrome.exe`. Empty when
    /// Windows will not say, as for some protected programs.
    pub process: String,
    /// The class name of the window.
    pub window_class: String,
}

/// The window in front right now. `None` when there is none, as during a
/// switch between two windows, and when it is a window of this app.
pub fn current() -> Option<FrontWindow> {
    let facts = window_facts::foreground()?;
    if facts.process == window_facts::own_process() {
        return None;
    }
    let window = HWND(facts.id as *mut c_void);
    Some(FrontWindow {
        window,
        process: program_name(facts.process).unwrap_or_default(),
        window_class: class(window),
    })
}

/// Lets a window through once for as long as it stays in front, however
/// many notices name it.
#[derive(Default)]
struct Once {
    last: Option<HWND>,
}

impl Once {
    fn pass(&mut self, front: FrontWindow) -> Option<FrontWindow> {
        if self.last == Some(front.window) {
            return None;
        }
        self.last = Some(front.window);
        Some(front)
    }
}

/// Reports every other window that comes to the front, for as long as it
/// lives.
pub struct Watcher {
    _notices: Subscription,
}

impl Watcher {
    /// Calls `on_change` on the thread of the service window each time a
    /// window of another program comes to the front.
    ///
    /// The notices are the [`message::FOREGROUND`] of the service window.
    /// They come from the hook that the full-screen watch sets, see
    /// [`crate::fullscreen::SystemScreen`], so that watch has to be
    /// running. In a test profile nothing sends them and this stays
    /// silent.
    pub fn attach(
        window: &ServiceWindow,
        mut on_change: impl FnMut(FrontWindow) + 'static,
    ) -> Self {
        let mut once = Once::default();
        let notices = window.subscribe(message::FOREGROUND, move |_| {
            // The notice arrives a moment after the fact. What counts is
            // the window that is in front now.
            if let Some(front) = current().and_then(|front| once.pass(front)) {
                on_change(front);
            }
        });
        Self { _notices: notices }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // These tests only look. They never bring a window to the front, and
    // they say nothing about what the user has open. The watcher itself
    // is tested on a hidden desktop, in `tests/system/foreground.rs`.

    fn front(number: usize) -> FrontWindow {
        FrontWindow {
            window: HWND(number as *mut c_void),
            process: "sample.exe".to_owned(),
            window_class: "Sample".to_owned(),
        }
    }

    #[test]
    fn the_window_in_front_can_be_described_if_there_is_one() {
        // During a test run anything can be in front, or nothing.
        if let Some(front) = current() {
            assert!(!front.window.is_invalid());
            assert!(!front.process.contains(['\\', '/']));
        }
    }

    #[test]
    fn a_window_is_reported_once_for_as_long_as_it_stays_in_front() {
        let mut once = Once::default();
        assert_eq!(once.pass(front(1)), Some(front(1)));
        assert_eq!(once.pass(front(1)), None);
        assert_eq!(once.pass(front(2)), Some(front(2)));
        // Coming back counts as a change.
        assert_eq!(once.pass(front(1)), Some(front(1)));
    }
}
