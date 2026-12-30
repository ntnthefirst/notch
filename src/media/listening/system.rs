//! The real ear: a loopback capture of the default output.

use windows::core::Error;

use super::{Deaf, Listening, Notify};
use crate::platform::loopback::Loopback;

/// Listens to this PC. Making it opens nothing.
#[derive(Default)]
pub struct SystemListening {
    capture: Option<Loopback>,
}

impl Listening for SystemListening {
    fn start(&mut self, bands: usize, notify: Notify) -> Result<(), Deaf> {
        self.stop();
        let capture = Loopback::start(bands, notify);
        self.capture = Some(capture.map_err(|error| Deaf(Error::from(error).code().0))?);
        Ok(())
    }

    fn stop(&mut self) {
        // Dropping it waits for its thread.
        self.capture = None;
    }
}
