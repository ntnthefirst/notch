//! The home page and the small notch. What they show belongs to the other
//! parts, and the rule for which of it shows sits in `src/smart` and is
//! applied by the host of the pages. What is left is what any page can ask
//! for and no other part owns: opening a link, and bringing the window of
//! an app to the front.

use std::sync::Arc;
use std::thread;

use super::{Part, With};
use crate::calls::WindowId;
use crate::net::{HttpsUrl, Purpose};
use crate::opener::Opener;
use crate::pages::Link;

/// The name of the thread that opens a link, for a debugger.
const THREAD: &str = "notch-link";

pub struct Tools {
    pub opener: Arc<dyn Opener>,
}

pub struct Home {
    opener: Arc<dyn Opener>,
}

impl Home {
    pub fn connect(tools: Tools) -> Self {
        Self {
            opener: tools.opener,
        }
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

impl Part for Home {}
