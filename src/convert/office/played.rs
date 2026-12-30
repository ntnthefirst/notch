//! An Office that is played by a script, for the tests of the engine.
//!
//! What it does with a file is in the name of the file: `busy`,
//! `protected` and `broken` fail that way, `nothing` reports success
//! without writing, `slow` takes a moment, and `hang` waits until it is
//! ended or until the test plays the user who answers.

use std::fs;
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use super::*;
use crate::platform::scratch::Scratch;

/// The process that is started for a session.
pub const PROCESS: u32 = 4321;
/// One that the user had open already.
const OF_THE_USER: u32 = 1234;
const SLOW: Duration = Duration::from_millis(300);
/// Long enough that a step of the script, on a PC that is busy with other
/// things, does not look like an Office that hangs.
pub const SHORT: Duration = Duration::from_secs(1);
pub const LONG: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq)]
pub enum Gate {
    Shut,
    Ended,
    Answered,
}

pub struct Played {
    log: Mutex<Vec<String>>,
    /// Every file that was opened, as the path that was given.
    opened: Mutex<Vec<PathBuf>>,
    running: Mutex<Vec<u32>>,
    /// The process every session says it runs in. `None` plays an
    /// Office that the user had open already.
    process: Option<u32>,
    pub refuses_to_start: Option<Fault>,
    /// Starting waits, the way a file called `hang` does.
    pub hangs_at_start: bool,
    /// The user has something open in what was started here.
    pub used: bool,
    gate: Mutex<Gate>,
    moved: Condvar,
}

impl Played {
    pub fn new(process: Option<u32>) -> Arc<Self> {
        Arc::new(Self {
            log: Mutex::new(Vec::new()),
            opened: Mutex::new(Vec::new()),
            running: Mutex::new(vec![OF_THE_USER; usize::from(process.is_none())]),
            process,
            refuses_to_start: None,
            hangs_at_start: false,
            used: false,
            gate: Mutex::new(Gate::Shut),
            moved: Condvar::new(),
        })
    }

    fn note(&self, line: String) {
        self.log.lock().unwrap().push(line);
    }

    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn opened(&self) -> Vec<PathBuf> {
        self.opened.lock().unwrap().clone()
    }

    /// Hangs until the gate opens, and says how it was opened.
    fn wait_at_gate(&self) -> Gate {
        let gate = self.gate.lock().unwrap();
        let shut = |gate: &mut Gate| *gate == Gate::Shut;
        *self.moved.wait_while(gate, shut).unwrap()
    }

    pub fn open_gate(&self, to: Gate) {
        *self.gate.lock().unwrap() = to;
        self.moved.notify_all();
    }

    /// Waits until the log holds this line, which the driver may write
    /// after the engine has given up on it.
    pub fn wait_for(&self, line: &str) {
        let end = Instant::now() + LONG;
        while !self.log().iter().any(|noted| noted == line) {
            assert!(Instant::now() < end, "never logged: {line}");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// The door hands out sessions that keep the script they came from.
struct Door(Arc<Played>);

impl Office for Door {
    fn running(&self, _: Program) -> Vec<u32> {
        self.0.running.lock().unwrap().clone()
    }

    fn start(&self, program: Program, before: &[u32]) -> Result<Box<dyn Session>, Fault> {
        assert_eq!(before, self.running(program));
        self.0.running.lock().unwrap().extend(self.0.process);
        self.0.note(format!("start {program:?}"));
        if self.0.hangs_at_start && self.0.wait_at_gate() == Gate::Ended {
            return Err(Fault::Failed);
        }
        match self.0.refuses_to_start {
            Some(fault) => Err(fault),
            None => Ok(Box::new(Playing(program, Arc::clone(&self.0)))),
        }
    }

    fn end(&self, program: Program, process: u32) -> bool {
        self.0.note(format!("end {program:?} {process}"));
        if !self.0.used {
            self.0.open_gate(Gate::Ended);
        }
        !self.0.used
    }
}

struct Playing(Program, Arc<Played>);

impl Session for Playing {
    fn process(&self) -> Option<u32> {
        self.1.process
    }

    fn convert(&mut self, source: &Path, result: &Path, wanted: Wanted) -> Result<(), Fault> {
        let name = source.file_name().unwrap().to_string_lossy().into_owned();
        self.1.opened.lock().unwrap().push(source.to_path_buf());
        self.1.note(format!("convert {name}"));
        assert_eq!(result.extension().unwrap(), wanted.extension());
        if name.contains("hang") && self.1.wait_at_gate() == Gate::Ended {
            return Err(Fault::Failed);
        }
        if name.contains("slow") {
            thread::sleep(SLOW);
        }
        match name.split('.').next().unwrap() {
            "busy" => Err(Fault::Busy),
            "protected" => Err(Fault::Protected),
            "broken" => Err(Fault::Failed),
            "nothing" => Ok(()),
            _ => {
                fs::write(result, format!("{name} as {wanted:?}")).unwrap();
                Ok(())
            }
        }
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        let mut running = self.1.running.lock().unwrap();
        running.retain(|process| Some(*process) != self.1.process);
        drop(running);
        self.1.note(format!("quit {:?}", self.0));
    }
}

pub struct Bench {
    pub scratch: Scratch,
    pub played: Arc<Played>,
    patience: Patience,
}

impl Bench {
    pub fn new(tag: &str, played: Arc<Played>) -> Self {
        let scratch = Scratch::new(tag);
        fs::create_dir(scratch.path().join("files")).unwrap();
        fs::create_dir(scratch.path().join("room")).unwrap();
        // Patient by default, so that a slow test run never looks like
        // an Office that hangs.
        let patience = Patience {
            start: LONG,
            document: LONG,
            grace: LONG,
        };
        Self {
            scratch,
            played,
            patience,
        }
    }

    /// Gives up on a document after a moment.
    pub fn impatient(mut self) -> Self {
        self.patience.document = SHORT;
        self
    }

    /// Gives up on a program that is being started after a moment.
    pub fn impatient_to_start(mut self) -> Self {
        self.patience.start = SHORT;
        self
    }

    /// Gives a cancelled Office only a moment to finish.
    pub fn graceless(mut self) -> Self {
        self.patience.grace = SHORT;
        self
    }

    pub fn file(&self, name: &str) -> PathBuf {
        let path = self.scratch.path().join("files").join(name);
        fs::write(&path, format!("the original {name}")).unwrap();
        path
    }

    pub fn engine(&self, inputs: Vec<PathBuf>, wanted: Wanted) -> Documents {
        Documents {
            inputs,
            wanted,
            office: Arc::new(Door(Arc::clone(&self.played))),
            room: self.scratch.path().join("room"),
            patience: self.patience,
        }
    }

    pub fn to_pdf(&self, names: &[&str]) -> Result<Vec<PathBuf>, Stop> {
        let inputs = names.iter().map(|name| self.file(name)).collect();
        self.engine(inputs, Wanted::Pdf).run(&Task::alone())
    }

    /// The names in the folder of the originals.
    pub fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.scratch.path().join("files"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Waits until a driver that was left behind has cleared up. Until
    /// then the folder of the test cannot be removed either.
    pub fn wait_for_empty_room(&self) {
        let end = Instant::now() + LONG;
        while !self.room_is_empty() {
            assert!(Instant::now() < end, "copies were left behind");
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn room_is_empty(&self) -> bool {
        fs::read_dir(self.scratch.path().join("room"))
            .unwrap()
            .count()
            == 0
    }
}
