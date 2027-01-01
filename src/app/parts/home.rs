//! The home page and the small notch. What they show belongs to the other
//! parts, and the rule for which of it shows sits in `src/smart` and is
//! applied by the host of the pages. What is left is what any page can ask
//! for and no other part owns: opening a link, bringing the window of an
//! app to the front, and going to an app whose icon was pressed. For that
//! it keeps which windows are open, so the pages know which icons lead
//! somewhere.

use std::sync::Arc;
use std::thread;

use super::{Part, With};
use crate::calls::port::Port as Calls;
use crate::calls::{OpenWindow, WindowId};
use crate::goto::{self, AppTarget};
use crate::net::{HttpsUrl, Purpose};
use crate::opener::Opener;
use crate::pages::{Link, Wants};

/// The name of the thread that opens a link, for a debugger.
const THREAD: &str = "notch-link";
const APP_THREAD: &str = "notch-app";

pub struct Tools {
    pub opener: Arc<dyn Opener>,
}

pub struct Home {
    opener: Arc<dyn Opener>,
    /// The windows that were open when the pages last changed what they
    /// show, front to back.
    windows: Vec<OpenWindow>,
    seen: Wants,
}

impl Home {
    pub fn connect(tools: Tools) -> Self {
        Self {
            opener: tools.opener,
            windows: Vec::new(),
            seen: Wants::NONE,
        }
    }

    /// The open windows, for the pages.
    pub fn windows(&self) -> &[OpenWindow] {
        &self.windows
    }

    /// Goes to an app: brings its window in front, or starts it when it
    /// has none.
    pub fn go_to(&self, target: &AppTarget, calls: &dyn Calls) {
        if !Self::raise(target, calls) && goto::openable(&target.app_id) {
            let (opener, id) = (Arc::clone(&self.opener), target.app_id.clone());
            let open = move || {
                let _ = opener.app(&id);
            };
            // Without a thread nothing starts, and the next press tries
            // again.
            let _ = thread::Builder::new()
                .name(APP_THREAD.to_owned())
                .spawn(open);
        }
    }

    /// Brings the window of the app in front. Returns whether one came.
    pub fn raise(target: &AppTarget, calls: &dyn Calls) -> bool {
        let found = goto::window(target, &calls.windows());
        found.is_some_and(|window| calls.bring_to_front(window).is_ok())
    }

    /// Lists the windows again when what the pages show has changed.
    /// Returns whether the panel has to be drawn again.
    fn look(&mut self, wants: Wants, calls: &dyn Calls) -> bool {
        // Listing windows is no work for every frame: once when the panel
        // or another page comes up is enough to say which icons lead
        // somewhere. A press looks again.
        if wants == self.seen {
            return false;
        }
        self.seen = wants;
        let windows = if wants == Wants::NONE {
            Vec::new()
        } else {
            calls.windows()
        };
        let changed = windows != self.windows;
        self.windows = windows;
        changed
    }

    /// Opens a link in the browser, which can take a second to answer.
    /// The user sees whether it did.
    pub fn open_link(&self, link: &Link) {
        let Ok(url) = HttpsUrl::parse(link.as_str(), Purpose::Link) else {
            return;
        };
        let opener = Arc::clone(&self.opener);
        let open = move || {
            let _ = opener.link(&url);
        };
        // Without a thread nothing opens, and the next click tries again.
        let _ = thread::Builder::new().name(THREAD.to_owned()).spawn(open);
    }

    /// Brings a window to the front. One that is gone by now stays gone.
    pub fn show_app(&self, window: WindowId, with: &mut With<'_>) {
        let _ = with.calls.bring_to_front(window);
    }
}

impl Part for Home {
    fn follow(&mut self, with: &mut With<'_>) {
        if self.look(with.wants, with.calls) {
            with.redraw();
        }
    }
}

#[cfg(test)]
mod tests;
