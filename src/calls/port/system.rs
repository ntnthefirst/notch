//! The real answers: the records Windows keeps for its privacy settings,
//! and the windows on the desktop.

use windows::core::Error;

use super::{NotRaised, Notify, OpenWindow, Port, Unread, Usage, WindowId};
use crate::platform::consent_store::{self, Watcher};
use crate::platform::windows_list;

/// The calls on this PC. Making it asks nothing.
#[derive(Default)]
pub struct SystemCalls {
    watcher: Option<Watcher>,
}

fn unread(error: Error) -> Unread {
    Unread(error.code().0)
}

impl Port for SystemCalls {
    fn usage(&self) -> Result<Vec<Usage>, Unread> {
        consent_store::read().map_err(unread)
    }

    fn watch(&mut self, notify: Notify) -> Result<(), Unread> {
        self.stop();
        self.watcher = Some(consent_store::watch(notify).map_err(unread)?);
        Ok(())
    }

    fn stop(&mut self) {
        // Dropping it waits for its thread.
        self.watcher = None;
    }

    fn windows(&self) -> Vec<OpenWindow> {
        windows_list::visible()
    }

    fn bring_to_front(&self, window: WindowId) -> Result<(), NotRaised> {
        windows_list::bring_to_front(window)
    }
}
