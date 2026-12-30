//! Office documents into PDF, and a PDF into a Word document, through
//! the user's own Office.
//!
//! Office is a program with a mind of its own: it can show a question
//! that nobody sees, or stop answering. So the work is done on a thread
//! of its own while the thread of the job watches the clock and the
//! cancel button. When time is up, the Office that was started for this
//! is ended; one that the user had open already is left alone, and the
//! work is given up without it.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::format::{Document, Kind};
use super::job::{Engine, Stop, Task};
use super::output::{PartFile, place};
use super::sealed::is_sealed;
use super::workspace::Workspace;
pub use crate::platform::office::Program;
use crate::strings::Text;
use crate::theme::convert::{
    OFFICE_DOCUMENT_TIMEOUT, OFFICE_POLL, OFFICE_START_TIMEOUT, PROCESS_KILL_WAIT,
};

#[cfg(test)]
mod played;
mod real;
#[cfg(test)]
mod tests;

/// What a file is turned into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Pdf,
    /// A Word document, from a PDF.
    Word,
}

impl Wanted {
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Word => "docx",
        }
    }
}

/// Why Office did not do what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It is busy or shows a question.
    Busy,
    /// The document needs a password.
    Protected,
    Failed,
}

/// The door to Office. Behind the real one is the Office on this PC;
/// tests put a scripted one in its place.
pub trait Office: Send + Sync + 'static {
    /// Starts a program, hidden and quiet. The session stays on the
    /// thread that asked for it and quits the program when dropped.
    fn start(&self, program: Program) -> Result<Box<dyn Session>, Fault>;

    /// Ends the process of a session that hangs. Called from another
    /// thread, and only with what [`Session::process`] gave.
    fn end(&self, program: Program, process: u32);
}

/// A running program of Office.
pub trait Session {
    /// The process behind it, when that was started for this session
    /// alone. `None` when it is the user's own or cannot be told.
    fn process(&self) -> Option<u32>;

    /// Opens `source` read-only and writes it to `result`, a path that
    /// ends in the extension of what is wanted.
    fn convert(&mut self, source: &Path, result: &Path, wanted: Wanted) -> Result<(), Fault>;
}

/// The program that turns a file of this kind into what is wanted.
pub const fn program_for(kind: Kind, wanted: Wanted) -> Option<Program> {
    match (wanted, kind) {
        (Wanted::Word, Kind::Pdf) | (Wanted::Pdf, Kind::Document(Document::Text)) => {
            Some(Program::Word)
        }
        (Wanted::Pdf, Kind::Document(Document::Sheet)) => Some(Program::Excel),
        (Wanted::Pdf, Kind::Document(Document::Slides)) => Some(Program::PowerPoint),
        _ => None,
    }
}

/// Whether the Office on this PC has every program these files need.
pub fn can_convert(inputs: &[PathBuf], wanted: Wanted) -> bool {
    let mut programs = inputs
        .iter()
        .filter_map(|input| program_for(super::kind_of(input), wanted));
    programs.all(crate::platform::office::installed)
}

/// How long Office gets.
#[derive(Clone, Copy, Debug)]
struct Patience {
    start: Duration,
    document: Duration,
    /// For finishing and quitting once it was told to stop.
    grace: Duration,
}

/// Turns every file into a new one beside the original.
pub struct Documents {
    inputs: Vec<PathBuf>,
    wanted: Wanted,
    office: Arc<dyn Office>,
    /// Where Office writes before a result goes to its place.
    room: PathBuf,
    patience: Patience,
}

impl Documents {
    pub fn new(inputs: Vec<PathBuf>, wanted: Wanted) -> Self {
        Self {
            inputs,
            wanted,
            office: Arc::new(real::Installed),
            room: Workspace::root(),
            patience: Patience {
                start: OFFICE_START_TIMEOUT,
                document: OFFICE_DOCUMENT_TIMEOUT,
                grace: PROCESS_KILL_WAIT,
            },
        }
    }

    /// The files that can be converted, each with its program, in the
    /// order they are done: program by program, so each starts once.
    fn plan(&self) -> Result<Vec<Work>, Stop> {
        let mut plan = Vec::new();
        for (index, input) in self.inputs.iter().enumerate() {
            let Some(program) = program_for(super::kind_of(input), self.wanted) else {
                continue;
            };
            let source = std::path::absolute(input).map_err(|_| Text::ConvertCannotRead)?;
            let mut file = File::open(&source).map_err(|_| Text::ConvertCannotRead)?;
            if is_sealed(&mut file) {
                return Err(Text::ConvertProtected.into());
            }
            plan.push(Work {
                index,
                source,
                program,
            });
        }
        if plan.is_empty() {
            return Err(Text::ConvertNothing.into());
        }
        plan.sort_by_key(|work| work.program as u8);
        Ok(plan)
    }

    /// Follows the driver until it is done, the job is cancelled or
    /// Office takes too long.
    fn watch(&self, task: &Task, driver: &mut Watched, count: usize) -> Result<Made, Stop> {
        let mut deadline = Instant::now() + self.patience.start;
        loop {
            match driver.hear() {
                Ok(Event::Starting) => deadline = Instant::now() + self.patience.start,
                Ok(Event::Started(..)) => deadline = Instant::now() + self.patience.document,
                Ok(Event::Converting(done)) => {
                    task.progress_in(done, count, 0.0);
                    deadline = Instant::now() + self.patience.document;
                }
                Ok(Event::Finished(result)) => return result,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(Text::ConvertOfficeFailed.into());
                }
            }
            let (stop, hangs) = match task.check() {
                Err(stop) => (stop, false),
                Ok(()) if Instant::now() >= deadline => (Text::ConvertOfficeBusy.into(), true),
                Ok(()) => continue,
            };
            driver.stopped.store(true, Ordering::Relaxed);
            // Cancelled in the middle of its work, Office gets a moment
            // to finish what it is doing and to quit by itself, which it
            // takes better than being ended. One that hangs gets none.
            let grace = if hangs {
                Duration::ZERO
            } else {
                self.patience.grace
            };
            if !driver.finishes_within(grace) {
                if let Some((program, process)) = driver.ours {
                    self.office.end(program, process);
                    // With its program gone the driver comes back at
                    // once, and takes what it had not finished with it.
                    driver.finishes_within(self.patience.grace);
                }
            }
            // An Office that is not ours to end keeps the driver until
            // the user has answered it. Whatever it still makes then is
            // thrown away: nobody is left to take it.
            return Err(stop);
        }
    }
}

/// The driver as the thread of the job sees it.
struct Watched {
    events: Receiver<Event>,
    /// Tells the driver to start nothing new.
    stopped: Arc<AtomicBool>,
    /// The program that runs now and its process, when that process is
    /// ours to end.
    ours: Option<(Program, u32)>,
}

impl Watched {
    /// The next thing the driver says, when it says it soon. Whatever is
    /// heard, here or while waiting for the end, keeps `ours` right: a
    /// start that went unheard would leave a hanging program running.
    fn hear(&mut self) -> Result<Event, RecvTimeoutError> {
        let event = self.events.recv_timeout(OFFICE_POLL)?;
        match event {
            Event::Starting => self.ours = None,
            Event::Started(program, process) => {
                self.ours = process.map(|process| (program, process));
            }
            Event::Converting(_) | Event::Finished(_) => {}
        }
        Ok(event)
    }

    /// Waits for the driver to be done, and says whether it was in time.
    /// What the driver had said already is heard out first.
    fn finishes_within(&mut self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        loop {
            match self.hear() {
                Ok(Event::Finished(_)) | Err(RecvTimeoutError::Disconnected) => return true,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) if Instant::now() >= end => return false,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl Engine for Documents {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let plan = self.plan()?;
        let count = plan.len();
        let (events, heard) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let driver = Driver {
            plan,
            wanted: self.wanted,
            office: Arc::clone(&self.office),
            room: self.room.clone(),
            events,
            stopped: Arc::clone(&stopped),
        };
        thread::Builder::new()
            .spawn(move || driver.run())
            .map_err(|_| Text::ConvertFailed)?;

        let mut watched = Watched {
            events: heard,
            stopped,
            ours: None,
        };
        let mut made = self.watch(task, &mut watched, count)?;
        task.check()?;
        // Back in the order the files were given.
        made.sort_by_key(|(index, _)| *index);
        let keep =
            |(_, part): (usize, PartFile)| part.keep().map_err(|_| Text::ConvertCannotWrite.into());
        let kept = made.into_iter().map(keep).collect();
        task.progress(1.0);
        kept
    }
}

/// One file to convert.
struct Work {
    /// Its place among the files that were given.
    index: usize,
    source: PathBuf,
    program: Program,
}

/// The results, each with the place of its original.
type Made = Vec<(usize, PartFile)>;

/// What the driver tells the thread that watches it.
enum Event {
    /// A program is being started.
    Starting,
    /// It runs, in this process if that is ours to end.
    Started(Program, Option<u32>),
    /// This many files are done and the next is being converted.
    Converting(usize),
    Finished(Result<Made, Stop>),
}

/// The thread that talks to Office. Everything of Office lives and ends
/// here, and so do the results until they are handed over complete.
struct Driver {
    plan: Vec<Work>,
    wanted: Wanted,
    office: Arc<dyn Office>,
    room: PathBuf,
    events: Sender<Event>,
    stopped: Arc<AtomicBool>,
}

impl Driver {
    fn run(self) {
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
            self.tell(Event::Starting)?;
            let mut session = self.office.start(program).map_err(reason)?;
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
        // Office puts an extension of its own behind a name it does not
        // know, so it writes under a plain name in a folder of ours.
        let result = room.path().join(format!("{}.{extension}", work.index));
        session
            .convert(&work.source, &result, self.wanted)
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
