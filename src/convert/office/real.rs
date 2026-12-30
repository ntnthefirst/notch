//! The Office that is installed on this PC, behind the door the engine
//! talks through.

use std::path::Path;

use super::{Fault, Office, Program, Session, Wanted};
use crate::platform::com::{Apartment, Threading};
use crate::platform::office::{self, Instance, Trouble};

pub struct Installed;

impl Office for Installed {
    fn running(&self, program: Program) -> Vec<u32> {
        office::running(program)
    }

    fn start(&self, program: Program, before: &[u32]) -> Result<Box<dyn Session>, Fault> {
        // Calls into Office wait for it without handling messages, which
        // is what a thread without windows should do.
        let apartment = Apartment::enter(Threading::Multi).map_err(|_| Fault::Failed)?;
        let instance = Instance::start(program, before);
        let instance = instance.map_err(|error| fault(office::trouble(&error)))?;
        Ok(Box::new(Running {
            instance,
            _apartment: apartment,
        }))
    }

    fn end(&self, program: Program, process: u32) -> bool {
        office::end(program, process)
    }
}

/// Fields are dropped in this order: Office is quit while the thread is
/// still in COM.
struct Running {
    instance: Instance,
    _apartment: Apartment,
}

impl Session for Running {
    fn process(&self) -> Option<u32> {
        self.instance.process()
    }

    fn convert(&mut self, source: &Path, result: &Path, wanted: Wanted) -> Result<(), Fault> {
        let written = match wanted {
            Wanted::Pdf => self.instance.to_pdf(source, result),
            Wanted::Word => self.instance.pdf_to_word(source, result),
        };
        written.map_err(|error| fault(office::trouble(&error)))
    }
}

fn fault(trouble: Trouble) -> Fault {
    match trouble {
        Trouble::Busy => Fault::Busy,
        Trouble::Protected => Fault::Protected,
        Trouble::Other => Fault::Failed,
    }
}
