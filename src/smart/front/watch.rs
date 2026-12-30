//! Hearing that another window came to the front.

use std::sync::Arc;

use super::{Front, FrontWindow, WindowId};
use crate::platform::service_window::{ServiceWindow, Subscription, message};

/// Lets a window through once for as long as it stays in front, however
/// many notices name it.
#[derive(Default)]
struct Once {
    last: Option<WindowId>,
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
    /// running. In a test profile only a test sends them.
    pub fn attach(
        window: &ServiceWindow,
        front: Arc<dyn Front>,
        mut on_change: impl FnMut(FrontWindow) + 'static,
    ) -> Self {
        let mut once = Once::default();
        let notices = window.subscribe(message::FOREGROUND, move |_| {
            // The notice arrives a moment after the fact. What counts is
            // the window that is in front now.
            if let Some(front) = front.current().and_then(|front| once.pass(front)) {
                on_change(front);
            }
        });
        Self { _notices: notices }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front(number: isize) -> FrontWindow {
        FrontWindow {
            window: WindowId::from_raw(number),
            process: "sample.exe".to_owned(),
            window_class: "Sample".to_owned(),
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
