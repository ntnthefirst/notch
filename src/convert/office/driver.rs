//! The thread that talks to Office. Everything of Office lives and ends
//! here, and so do the results until they are handed over complete.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};

use super::{Documents, Fault, Made, Office, Program, Session, Wanted, Watched, Work};
use crate::convert::job::Stop;
use crate::convert::output::{PartFile, place};
use crate::convert::workspace::Workspace;
use crate::strings::Text;

/// What the driver tells the thread that watches it.
pub(super) enum Event {
    /// A program is being started, next to these processes of it.
    Starting(Program, Vec<u32>),
    /// It runs, in this process if that is ours to end.
    Started(Program, Option<u32>),
    /// This many files are done and the next is being converted.
    Converting(usize),
    Finished(Result<Made, Stop>),
}

pub(super) struct Driver {
    plan: Vec<Work>,
    wanted: Wanted,
    office: Arc<dyn Office>,
    room: PathBuf,
    events: Sender<Event>,
    /// Set when nothing new may be started.
    stopped: Arc<AtomicBool>,
}

impl Driver {
    /// A driver for this work, and the view another thread has of it.
    pub fn new(plan: Vec<Work>, job: &Documents) -> (Self, Watched) {
        let (events, heard) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let office = Arc::clone(&job.office);
        let watched = Watched::new(heard, Arc::clone(&stopped), office, job.patience);
        let driver = Self {
            plan,
            wanted: job.wanted,
            office: Arc::clone(&job.office),
            room: job.room.clone(),
            events,
            stopped,
        };
        (driver, watched)
    }

    pub fn run(self) {
        let result = self.convert_all();
        // When nobody listens any more, the results are dropped here,
        // which removes them.
        let _ = self.events.send(Event::Finished(result));
    }

    fn convert_all(&self) -> Result<Made, Stop> {
        let room = Workspace::create(&self.room).map_err(|_| Text::ConvertCannotWrite)?;
        let mut made = Vec::new();
        for group in self.plan.chunk_by(|one, next| one.program == next.program) {
            let program = group[0].program;
            let before = self.office.running(program);
            self.tell(Event::Starting(program, before.clone()))?;
            let mut session = self.office.start(program, &before).map_err(reason)?;
            self.tell(Event::Started(program, session.process()))?;
            for work in group {
                self.tell(Event::Converting(made.len()))?;
                let part = self.convert(session.as_mut(), work, &room)?;
                made.push((work.index, part));
            }
            // The session ends here: its program is quit before the
            // next one starts.
        }
        Ok(made)
    }

    fn convert(
        &self,
        session: &mut dyn Session,
        work: &Work,
        room: &Workspace,
    ) -> Result<PartFile, Stop> {
        let extension = self.wanted.extension();
        let (folder, stem) = place(&work.source).ok_or(Text::ConvertNothing)?;
        let part =
            PartFile::create(&folder, &stem, extension).map_err(|_| Text::ConvertCannotWrite)?;
        let copy = room.copy_of(work.index, &work.source)?;
        // Office puts an extension of its own behind a name it does not
        // know, so it writes under a plain name in a folder of ours.
        let result = room.path().join(format!("{}.{extension}", work.index));
        session
            .convert(&copy, &result, self.wanted)
            .map_err(reason)?;
        if !result.is_file() {
            return Err(Text::ConvertOfficeFailed.into());
        }
        part.fill_from(&result)?;
        Ok(part)
    }

    /// Reports to the watching thread before every step. When that
    /// thread stopped the work or is gone, there is no next step.
    fn tell(&self, event: Event) -> Result<(), Stop> {
        if self.stopped.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        self.events.send(event).map_err(|_| Stop::Cancelled)
    }
}

fn reason(fault: Fault) -> Stop {
    match fault {
        Fault::Busy => Text::ConvertOfficeBusy.into(),
        Fault::Protected => Text::ConvertProtected.into(),
        Fault::Failed => Text::ConvertOfficeFailed.into(),
    }
}
