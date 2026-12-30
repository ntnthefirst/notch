//! The real screens, through the driver of the built-in panel and the
//! cable of a monitor.

use super::Dimmer;
use crate::platform::brightness::Screens;
use crate::system::brightness::{Percent, Refusal, Screen};

/// The screens of this PC. Making it asks nothing; they are found by the
/// first question.
#[derive(Default)]
pub struct SystemDimmer {
    screens: Option<Screens>,
}

impl SystemDimmer {
    fn open(&mut self) -> &mut Screens {
        self.screens.get_or_insert_with(Screens::open)
    }
}

impl Dimmer for SystemDimmer {
    fn screens(&mut self) -> Vec<Screen> {
        self.open().list()
    }

    fn refresh(&mut self) {
        match &mut self.screens {
            Some(screens) => screens.refresh(),
            // Finding them reads them.
            None => self.reconnect(),
        }
    }

    fn reconnect(&mut self) {
        // The old handles go first: a monitor talks to one at a time.
        self.screens = None;
        self.open();
    }

    fn set(&mut self, index: usize, wanted: Percent) -> Result<Percent, Refusal> {
        self.open().set(index, wanted)
    }
}
