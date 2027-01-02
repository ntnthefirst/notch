//! Updates with real processes, from the press of the button to the end:
//! one version passes the app on to the next, or gets it back. The program
//! that is replaced is a copy of the dev build below the test profile, and
//! the release comes from files beside it.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Instant;

use notch::dev::desktop::IsolatedDesktop;
use notch::platform::folders;
use notch::platform::process::{Child, Command, Outcome};
use notch::platform::window::WindowId;
use notch::ports::{FAKE_PROGRAM, FAKE_SERVER};
use notch::settings::{Document, store};
use notch::storage::DataDir;
use notch::updates::Version;
use notch::updates::record::{Newer, Record};
use notch::updates::testing::answer;

use super::panel::{POLL, close_panel, panel_window};
use super::{NOTCH, PATIENCE, Scratch};

const VERSION: &str = "99.0.0";

struct Bench {
    isolated: IsolatedDesktop,
    profile: PathBuf,
    program: PathBuf,
    old: Vec<u8>,
    _scratch: Scratch,
}

impl Bench {
    /// A profile in which a look found that `new` is the next version.
    fn new(test: &str, new: &[u8]) -> Self {
        let scratch = Scratch::new(test);
        let profile = scratch.path("profile");
        let (program, server) = (profile.join(FAKE_PROGRAM), profile.join(FAKE_SERVER));
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::create_dir_all(&server).unwrap();
        let old = without_debugging(NOTCH.as_ref());
        fs::write(&program, &old).unwrap();
        fs::write(server.join("notch.exe"), new).unwrap();
        fs::write(server.join("latest"), answer(VERSION, new).unwrap()).unwrap();
        let data = DataDir::new(&profile);
        Record {
            newer: Some(Newer {
                version: Version::parse(VERSION).unwrap(),
                notes: String::new(),
                installable: true,
            }),
            ..Record::default()
        }
        .save(&data);
        let mut document = Document::default();
        let mut settings = document.settings().clone();
        settings.general.first_run_done = true;
        document.set(settings);
        store::save(&data, &document).unwrap();
        Self {
            isolated: IsolatedDesktop::create().unwrap(),
            old,
            profile,
            program,
            _scratch: scratch,
        }
    }

    /// Starts the old version, and presses the button in it. What it
    /// starts ends with the child that is returned, whatever happens.
    fn update(&self) -> Child {
        Command::new(&self.program)
            .arg("--test-profile")
            .arg(&self.profile)
            .arg("--update")
            .on_desktop(self.isolated.startup_name())
            .start()
            .unwrap()
    }

    fn record(&self) -> Record {
        Record::load(&DataDir::new(&self.profile))
    }

    /// The names of the files beside the program, with its own.
    fn files(&self) -> Vec<String> {
        let files = fs::read_dir(self.program.parent().unwrap()).unwrap();
        files
            .flatten()
            .map(|file| file.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn panel(&self) -> WindowId {
        panel_window(&self.isolated, &self.profile)
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + 2 * PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        thread::sleep(POLL);
    }
}

/// The program at `path` without what is only there for a debugger, which
/// makes a dev build larger than an update may be. Those sections come
/// last, and their names are references that start with a slash.
fn without_debugging(path: &Path) -> Vec<u8> {
    let mut bytes = fs::read(path).unwrap();
    let number = |bytes: &[u8], at: usize| {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    };
    let start = number(&bytes, 0x3C);
    let count = number(&bytes, start + 4) >> 16;
    let sections = start + 24 + (number(&bytes, start + 20) & 0xFFFF);
    let at = |index: usize| sections + 40 * index;
    let kept = (0..count).position(|index| bytes[at(index)] == b'/');
    let kept = kept.unwrap();
    assert!((kept..count).all(|index| bytes[at(index)] == b'/'));
    let (image, file) = (number(&bytes, at(kept) + 12), number(&bytes, at(kept) + 20));
    bytes[start + 6] = kept as u8;
    // The list of symbols stood behind them.
    bytes[start + 12..start + 20].fill(0);
    bytes[start + 80..start + 84].copy_from_slice(&(image as u32).to_le_bytes());
    bytes.truncate(file);
    bytes
}

/// The program at `path`, made into one that Windows takes to have windows
/// of its own, as the check of an update wants it.
fn without_console(path: &Path) -> Vec<u8> {
    let mut bytes = fs::read(path).unwrap();
    let start = u32::from_le_bytes(bytes[0x3C..0x40].try_into().unwrap()) as usize;
    assert_eq!(bytes[start + 92], 3);
    bytes[start + 92] = 2;
    bytes
}

#[test]
fn the_new_version_takes_over_and_the_old_one_is_gone() {
    // What comes behind the end of a program makes no difference to it.
    let mut new = without_debugging(NOTCH.as_ref());
    new.extend(b"a newer version");
    let bench = Bench::new("update", &new);
    let old = bench.update();
    // It passed the app on, and only then it ended.
    assert!(old.observer().unwrap().is_gone_within(2 * PATIENCE));
    assert_eq!(old.wait(PATIENCE).unwrap(), Outcome::Exited(0));
    assert!(fs::read(&bench.program).unwrap() == new);
    let panel = bench.panel();
    until("the old version is still there", || {
        bench.files() == ["notch.exe"]
    });
    let record = bench.record();
    assert_eq!((record.fell_back, record.misplaced), (None, false));
    close_panel(&bench.isolated, panel);
    until("the new version did not end", || {
        // Windows lets nobody change a program that runs.
        fs::OpenOptions::new()
            .write(true)
            .open(&bench.program)
            .is_ok()
    });
}

#[test]
fn a_version_that_does_not_start_gives_the_app_back() {
    let program = folders::system().unwrap().join("where.exe");
    let bench = Bench::new("fall back", &without_console(&program));
    let old = bench.update();
    until("nobody wrote down that it failed", || {
        bench.record().fell_back.is_some()
    });
    // The same process goes on, as the old version, with its panel.
    let panel = bench.panel();
    let record = bench.record();
    assert_eq!(record.fell_back, Version::parse(VERSION));
    assert!(!record.misplaced);
    assert_eq!(bench.files(), ["notch.exe"]);
    assert!(fs::read(&bench.program).unwrap() == bench.old);
    close_panel(&bench.isolated, panel);
    assert_eq!(old.wait(PATIENCE).unwrap(), Outcome::Exited(0));
}
