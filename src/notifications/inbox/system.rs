//! The real inbox: the notification listener of Windows.

use std::thread;

use windows::core::Error;

use super::{Inbox, OnAnswer, OnLook, OnUpdate, Shows, look_at};
use crate::notifications::{Demand, ListenError, Watcher};
use crate::platform::com;
use crate::platform::notification_listener::{self, Listener};

fn unavailable(error: Error) -> ListenError {
    ListenError::Unavailable(error.code().0)
}

/// The notifications of this PC. Making it asks nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemInbox;

impl Inbox for SystemInbox {
    fn request_access(&self, on_answer: OnAnswer) -> Result<(), ListenError> {
        Listener::open()?.request_access(on_answer)
    }

    /// On a thread of its own: Windows answers through another process.
    fn look(&self, shows: Shows, on_look: OnLook) -> Result<(), ListenError> {
        // This thread may be the first to make the listener and is gone
        // before the others are.
        com::stay_loaded().map_err(unavailable)?;
        let worker = thread::Builder::new().name("notification-look".to_owned());
        let spawned = worker.spawn(move || {
            // Without a listener nothing is known, and nothing is shown.
            if let Ok(listener) = Listener::open() {
                on_look(look_at(&listener, &shows));
            }
        });
        spawned
            .map(|_| ())
            .map_err(|error| unavailable(Error::from(error)))
    }

    fn watch(&self, demand: Demand, on_update: OnUpdate) -> Result<Watcher, ListenError> {
        notification_listener::watch(demand, on_update)
            .map_err(|error| unavailable(Error::from(error)))
    }
}
