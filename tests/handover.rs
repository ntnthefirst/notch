//! Files on their way from a helper to the panel, end to end: hidden
//! child processes on a test profile, and a stand-in for the panel that
//! listens on the pipe of that profile.
//!
//! Every child gets its test profile first, so none of them can reach the
//! panel of the user, whatever else is on its command line.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notch::dev::desktop::IsolatedDesktop;
use notch::handover::{EXIT_BAD_FILES, EXIT_NO_PANEL, EXIT_NOT_DELIVERED, Inbox, Incoming};
use notch::ipc::server::{Server, listen};
use notch::ipc::{self, Request, Response};
use notch::platform::process::{Child, Command, Outcome};
use notch::profile::Profile;
use notch::shelf::targets::Target;
use notch::strings::{Lang, Text};
use notch::theme::handover::QUIET_MS;

/// The dev build of the app that cargo made for these tests.
const NOTCH: &str = env!("CARGO_BIN_EXE_notch");

/// Plenty for a process that starts, does one thing and exits, also on a
/// machine that is busy with something else.
const PATIENCE: Duration = Duration::from_secs(30);

/// A folder for one test, under the build output, removed afterwards. The
/// spaces in its name make every path in it need quoting.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let name = format!("notch handover {test} {}", std::process::id());
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// A file that exists, for a helper to hand over.
    fn file(&self, name: &str) -> PathBuf {
        let path = self.path(name);
        fs::write(&path, b"x").unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Deliver = Box<dyn FnMut(Incoming) + Send>;

/// The panel's side of the pipe of one test profile, as the panel will run
/// it: every request goes to an inbox, which hands complete selections to
/// a callback.
struct Panel {
    inbox: Arc<Mutex<Inbox<Deliver>>>,
    events: Receiver<Incoming>,
    requests: Receiver<usize>,
    started: Instant,
    _server: Server,
}

impl Panel {
    fn listen(profile_dir: &Path) -> Self {
        let endpoint = ipc::endpoint(&Profile::test(profile_dir));
        let (sink, events) = mpsc::channel();
        let (seen, requests) = mpsc::channel();
        let deliver: Deliver = Box::new(move |incoming| {
            let _ = sink.send(incoming);
        });
        let inbox = Arc::new(Mutex::new(Inbox::new(deliver)));
        let started = Instant::now();
        let taking = Arc::clone(&inbox);
        let server = Server::spawn(listen(&endpoint).unwrap(), move |request| {
            if let Request::Files { files, .. } = &request {
                let _ = seen.send(files.len());
            }
            let now_ms = started.elapsed().as_millis() as u64;
            let answer = taking.lock().unwrap().take(request, now_ms);
            answer.unwrap_or_else(|_| Response::Refused("Not for this test.".to_owned()))
        })
        .unwrap();
        Self {
            inbox,
            events,
            requests,
            started,
            _server: server,
        }
    }

    /// What the callback got up to now, without waiting for anything.
    fn events_so_far(&self) -> Vec<Incoming> {
        self.inbox.lock().unwrap().tick(0);
        self.events.try_iter().collect()
    }

    /// What the callback gets once the quiet moment after the last file
    /// has passed. The time is handed in, so nothing here has to sleep.
    fn events_after_the_quiet_moment(&self) -> Vec<Incoming> {
        let later = self.started.elapsed().as_millis() as u64 + QUIET_MS;
        self.inbox.lock().unwrap().tick(later);
        self.events.try_iter().collect()
    }

    /// How many files each request brought, in the order they came.
    fn request_sizes(&self) -> Vec<usize> {
        self.requests.try_iter().collect()
    }
}

/// A helper on the test profile in `profile_dir`, started out of sight.
fn helper(profile_dir: &Path, desktop: &IsolatedDesktop, option: &str) -> Command {
    Command::new(NOTCH)
        .arg("--test-profile")
        .arg(profile_dir)
        .arg(option)
        .on_desktop(desktop.startup_name())
}

fn exit_code(child: &Child) -> u32 {
    match child.wait(PATIENCE).unwrap() {
        Outcome::Exited(code) => code,
        other => panic!("the helper did not end by itself: {other:?}"),
    }
}

#[test]
fn each_option_brings_its_file_to_the_panel_as_its_own_action() {
    let scratch = Scratch::new("options");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile_dir = scratch.path("profile");
    let panel = Panel::listen(&profile_dir);
    let file = scratch.file("caf\u{e9} plan (2).txt");

    for (option, action) in [
        ("--keep", Target::Keep),
        ("--convert", Target::Convert),
        ("--send", Target::Phone),
    ] {
        let child = helper(&profile_dir, &isolated, option)
            .arg(&file)
            .start()
            .unwrap();
        assert_eq!(exit_code(&child), 0, "{option}");
        // The helper is gone, and the panel still waits for more files.
        assert!(panel.events_so_far().is_empty());

        let expected = Incoming {
            action,
            files: vec![file.clone()],
        };
        assert_eq!(panel.events_after_the_quiet_moment(), [expected]);
    }
}

#[test]
fn a_path_that_is_not_whole_arrives_whole() {
    let scratch = Scratch::new("relative");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile_dir = scratch.path("profile");
    let panel = Panel::listen(&profile_dir);

    // The helper starts in the folder of this test, where the manifest is.
    let child = helper(&profile_dir, &isolated, "--keep")
        .arg("Cargo.toml")
        .start()
        .unwrap();
    assert_eq!(exit_code(&child), 0);

    let whole = std::env::current_dir().unwrap().join("Cargo.toml");
    let events = panel.events_after_the_quiet_moment();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].files, [whole]);
}

#[test]
fn the_helpers_of_one_selection_arrive_as_one_event() {
    // Explorer starts one helper for each selected file.
    let scratch = Scratch::new("selection");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile_dir = scratch.path("profile");
    let panel = Panel::listen(&profile_dir);
    let files: Vec<PathBuf> = (0..12)
        .map(|number| scratch.file(&format!("foto {number}.png")))
        .collect();

    let children: Vec<Child> = files
        .iter()
        .map(|file| {
            helper(&profile_dir, &isolated, "--convert")
                .arg(file)
                .start()
                .unwrap()
        })
        .collect();
    for child in &children {
        assert_eq!(exit_code(child), 0);
    }

    assert_eq!(panel.request_sizes(), [1; 12]);
    let mut events = panel.events_after_the_quiet_moment();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].action, Target::Convert);
    // The helpers race, so the order is the order they got through.
    events[0].files.sort();
    let mut expected = files;
    expected.sort();
    assert_eq!(events[0].files, expected);
}

#[test]
fn one_long_command_line_arrives_as_one_event_in_its_order() {
    let scratch = Scratch::new("line");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile_dir = scratch.path("profile");
    let panel = Panel::listen(&profile_dir);
    let files: Vec<PathBuf> = (0..90)
        .map(|number| scratch.file(&format!("blad {number:02}.pdf")))
        .collect();

    let mut launch = helper(&profile_dir, &isolated, "--send");
    for file in &files {
        launch = launch.arg(file);
    }
    let child = launch.start().unwrap();
    assert_eq!(exit_code(&child), 0);

    assert_eq!(panel.request_sizes(), [files.len()]);
    let expected = Incoming {
        action: Target::Phone,
        files,
    };
    assert_eq!(panel.events_after_the_quiet_moment(), [expected]);
}

#[test]
fn without_a_panel_the_helper_says_so_in_one_sentence_and_has_its_own_exit_code() {
    let scratch = Scratch::new("nobody");
    let isolated = IsolatedDesktop::create().unwrap();
    let output = scratch.path("output.txt");
    let file = scratch.file("a.txt");

    let child = helper(&scratch.path("profile"), &isolated, "--keep")
        .arg(&file)
        .output_to(&output)
        .start()
        .unwrap();
    assert_eq!(exit_code(&child), u32::from(EXIT_NO_PANEL));

    // In the display language of this PC, whichever of the two that is.
    let said = fs::read_to_string(&output).unwrap();
    let sentences = Lang::ALL.map(|lang| Text::HandoverNoPanel.get(lang));
    assert!(sentences.contains(&said.trim_end()), "{said:?}");
    assert_eq!(said.trim_end().lines().count(), 1);
}

#[test]
fn a_file_that_is_not_there_never_reaches_the_panel() {
    let scratch = Scratch::new("missing");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile_dir = scratch.path("profile");
    let panel = Panel::listen(&profile_dir);
    let output = scratch.path("output.txt");

    let child = helper(&profile_dir, &isolated, "--keep")
        .arg(scratch.file("er wel.txt"))
        .arg(scratch.path("er niet.txt"))
        .output_to(&output)
        .start()
        .unwrap();
    assert_eq!(exit_code(&child), u32::from(EXIT_BAD_FILES));

    let said = fs::read_to_string(&output).unwrap();
    let sentences = Lang::ALL.map(|lang| Text::HandoverMissing.get(lang));
    assert!(sentences.contains(&said.trim_end()), "{said:?}");
    // The sentence names no file.
    assert!(!said.contains("er niet"));
    assert!(panel.request_sizes().is_empty());
    assert!(panel.events_after_the_quiet_moment().is_empty());
}

#[test]
fn an_option_without_a_file_is_a_wrong_command_line() {
    let scratch = Scratch::new("usage");
    let isolated = IsolatedDesktop::create().unwrap();
    let output = scratch.path("output.txt");

    let child = helper(&scratch.path("profile"), &isolated, "--convert")
        .output_to(&output)
        .start()
        .unwrap();
    // 2 is the exit code for a command line that was not understood.
    assert_eq!(exit_code(&child), 2);
    assert!(fs::read_to_string(&output).unwrap().contains("--convert"));
}

#[test]
fn a_panel_that_will_not_have_the_files_is_told_apart_from_no_panel() {
    let scratch = Scratch::new("refused");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile_dir = scratch.path("profile");
    let endpoint = ipc::endpoint(&Profile::test(&profile_dir));
    let _server = Server::spawn(listen(&endpoint).unwrap(), |_| {
        Response::Refused("No.".to_owned())
    })
    .unwrap();
    let output = scratch.path("output.txt");

    let child = helper(&profile_dir, &isolated, "--send")
        .arg(scratch.file("a.txt"))
        .output_to(&output)
        .start()
        .unwrap();
    assert_eq!(exit_code(&child), u32::from(EXIT_NOT_DELIVERED));

    let said = fs::read_to_string(&output).unwrap();
    let sentences = Lang::ALL.map(|lang| Text::HandoverRefused.get(lang));
    assert!(sentences.contains(&said.trim_end()), "{said:?}");
}
