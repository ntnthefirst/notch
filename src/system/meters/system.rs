//! The real meters: what Windows keeps about this PC.

use windows::core::Error;

use super::{Meters, Unread};
use crate::platform::health;
use crate::platform::power::{self, Subscription};
use crate::platform::service_window::Handle;
use crate::system::battery::Reading;
use crate::widgets::local::system::{CpuTimes, Memory};

/// The meters of this PC. Making it asks nothing. The power notices
/// arrive at the service window as
/// [`crate::platform::service_window::message::POWER`].
pub struct SystemMeters {
    window: Handle,
    notices: Option<Subscription>,
}

impl SystemMeters {
    pub fn new(window: Handle) -> Self {
        Self {
            window,
            notices: None,
        }
    }
}

fn unread(error: Error) -> Unread {
    Unread(error.code().0)
}

impl Meters for SystemMeters {
    fn power(&self) -> Result<Reading, Unread> {
        power::read().map_err(unread)
    }

    fn listen(&mut self) -> Result<(), Unread> {
        if self.notices.is_none() {
            let notices = Subscription::register(self.window.raw());
            self.notices = Some(notices.map_err(unread)?);
        }
        Ok(())
    }

    fn processor(&self) -> Option<CpuTimes> {
        health::cpu_times()
    }

    fn memory(&self) -> Option<Memory> {
        health::memory()
    }
}
