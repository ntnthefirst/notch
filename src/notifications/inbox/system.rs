//! The real inbox: the notification listener of Windows.

use windows::core::Error;

use super::{Inbox, OnAnswer, OnUpdate};
use crate::notifications::{Demand, ListenError, Watcher};
use crate::platform::notification_listener::{self, Listener};

/// The notifications of this PC. Making it asks nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemInbox;

impl Inbox for SystemInbox {
    fn request_access(&self, on_answer: OnAnswer) -> Result<(), ListenError> {
        Listener::open()?.request_access(on_answer)
    }

    fn watch(&self, demand: Demand, on_update: OnUpdate) -> Result<Watcher, ListenError> {
        notification_listener::watch(demand, on_update)
            .map_err(|error| ListenError::Unavailable(Error::from(error).code().0))
    }
}
