//! Office documents into PDF, and a PDF into a Word document, through
//! the user's own Office.
//!
//! Office is a program with a mind of its own: it can show a question
//! that nobody sees, or stop answering. So the work is done on a thread
//! of its own while the thread of the job watches the clock and the
//! cancel button. When time is up, the Office that was started for this
//! is ended; one that the user had open already is left alone, and the
//! work is given up without it.
//!
//! [`driver`] is the thread that talks to Office, [`watch`] the one that
//! keeps an eye on it.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use self::driver::Driver;
use self::watch::Watched;
use super::format::{Document, Kind};
use super::job::{Engine, Stop, Task};
use super::output::PartFile;
use super::sealed::is_sealed;
use super::workspace::Workspace;
pub use crate::platform::office::Program;
use crate::strings::Text;
use crate::theme::convert::{OFFICE_DOCUMENT_TIMEOUT, OFFICE_START_TIMEOUT, PROCESS_KILL_WAIT};

mod driver;
#[cfg(test)]
mod played;
mod real;
#[cfg(test)]
mod tests;
mod watch;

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
    /// The processes that run a program now, whoever started them.
    fn running(&self, program: Program) -> Vec<u32>;

    /// Starts a program, hidden and quiet. `before` is what ran it until
    /// now, to tell afterwards whose it is. The session stays on the
    /// thread that asked for it and quits the program when dropped.
    fn start(&self, program: Program, before: &[u32]) -> Result<Box<dyn Session>, Fault>;

    /// Ends a process that hangs, unless the user works in it by now,
    /// and says whether it did. Called from another thread, and only for
    /// a process that is certain to be started here.
    fn end(&self, program: Program, process: u32) -> bool;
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

/// Turns every file into a new one beside the original. Office only ever
/// opens copies, in a folder of ours.
pub struct Documents {
    inputs: Vec<PathBuf>,
    wanted: Wanted,
    office: Arc<dyn Office>,
    /// Where the copies are, and what Office makes of them.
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
}

impl Engine for Documents {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let plan = self.plan()?;
        let count = plan.len();
        let (driver, watched) = Driver::new(plan, self);
        thread::Builder::new()
            .spawn(move || driver.run())
            .map_err(|_| Text::ConvertFailed)?;

        let mut made = watched.follow(task, count)?;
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
