//! Child processes of the harness: hidden, on a desktop of their own, and
//! never outliving the test that started them.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use notch::dev::desktop::{self, IsolatedDesktop};
use notch::dev::guard::{EXIT_REFUSED, REFUSAL};
use notch::dev::process::{Child, Launch, Outcome};
use notch::dev::report::Report;
use notch::dev::scenes;
use notch::profile::Profile;

/// The dev build of the app that cargo made for these tests.
const NOTCH: &str = env!("CARGO_BIN_EXE_notch");

/// Plenty for a process that starts, does one thing and exits, also on a
/// machine that is busy with something else.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long the tests let a child hang before they stop it.
const SHORT: Duration = Duration::from_millis(600);

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// A folder for one test, under the build output, removed afterwards. The
/// spaces in its name make every path in it need quoting.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let name = format!("notch children {test} {}", std::process::id());
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn notch() -> Launch {
    Launch::new(NOTCH)
}

/// Starts a child that stays alive far longer than any test waits.
fn start_idle(desktop: &IsolatedDesktop) -> Child {
    notch().arg("--idle").on_desktop(desktop).start().unwrap()
}

#[test]
fn a_child_on_the_isolated_desktop_reports_that_desktop_and_its_test_identity() {
    let scratch = Scratch::new("report");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile_dir = scratch.path("profile");
    let report_file = scratch.path("report.txt");

    let child = notch()
        .arg("--test-profile")
        .arg(&profile_dir)
        .arg("--report")
        .arg(&report_file)
        .on_desktop(&isolated)
        .start()
        .unwrap();
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));

    let report = Report::parse(&fs::read_to_string(&report_file).unwrap()).unwrap();
    let expected = Profile::test(&profile_dir);
    assert_eq!(report.desktop, isolated.name());
    assert_eq!(report.profile, "test");
    assert_eq!(Path::new(&report.data_dir), profile_dir);
    assert_eq!(report.mutex, expected.mutex_name());
    assert_eq!(report.window_class, expected.window_class());
}

#[test]
fn a_child_without_a_desktop_of_its_own_shares_the_desktop_of_the_test() {
    // Safe on any desktop: --report writes a file and exits. The test
    // profile makes sure of that twice over. Should the command ever get
    // lost on the way, what is left is a test profile in run mode, which
    // refuses to start here.
    let scratch = Scratch::new("shared");
    let report_file = scratch.path("report.txt");

    let child = notch()
        .arg("--test-profile")
        .arg(scratch.path("profile"))
        .arg("--report")
        .arg(&report_file)
        .start()
        .unwrap();
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));

    let report = Report::parse(&fs::read_to_string(&report_file).unwrap()).unwrap();
    let own = desktop::current_thread_desktop_name().unwrap();
    assert_eq!(report.desktop, own);
    assert!(!desktop::is_harness_name(&report.desktop));
}

#[test]
fn a_test_profile_runs_on_a_harness_desktop() {
    let scratch = Scratch::new("accepted");
    let isolated = IsolatedDesktop::create().unwrap();

    let child = notch()
        .arg("--test-profile")
        .arg(scratch.path("profile"))
        .on_desktop(&isolated)
        .start()
        .unwrap();
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));
}

#[test]
fn a_test_profile_refuses_to_run_outside_a_harness_desktop() {
    // The desktop is hidden like a harness desktop, but does not carry
    // the harness name. To the app it is as wrong a place as the desktop
    // of the user, and even a broken refusal could not show anything.
    let scratch = Scratch::new("refused");
    let unmarked = IsolatedDesktop::create_unmarked().unwrap();
    let output = scratch.path("output.txt");

    let child = notch()
        .arg("--test-profile")
        .arg(scratch.path("profile"))
        .on_desktop(&unmarked)
        .output_to(&output)
        .start()
        .unwrap();
    assert_eq!(
        child.wait(PATIENCE).unwrap(),
        Outcome::Exited(u32::from(EXIT_REFUSED))
    );
    assert_eq!(fs::read_to_string(&output).unwrap().trim_end(), REFUSAL);
}

#[test]
fn allowing_visibility_lifts_the_refusal() {
    let scratch = Scratch::new("allowed");
    let unmarked = IsolatedDesktop::create_unmarked().unwrap();

    let child = notch()
        .arg("--test-profile")
        .arg(scratch.path("profile"))
        .arg("--allow-visible")
        .on_desktop(&unmarked)
        .start()
        .unwrap();
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));
}

#[test]
fn a_wrong_command_line_is_reported_on_the_error_output() {
    let scratch = Scratch::new("usage");
    let isolated = IsolatedDesktop::create().unwrap();
    let output = scratch.path("output.txt");

    let child = notch()
        .arg("--no-such-option")
        .on_desktop(&isolated)
        .output_to(&output)
        .start()
        .unwrap();
    // 2 is the exit code for a command line that was not understood.
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(2));
    assert!(
        fs::read_to_string(&output)
            .unwrap()
            .contains("--no-such-option")
    );
}

#[test]
fn a_hook_without_a_panel_ends_well_and_says_nothing() {
    // The program that runs a hook reads its output and its exit code,
    // and takes anything but silence and 0 as something to act on. That
    // holds for a command line that makes no sense as well.
    let scratch = Scratch::new("hook");
    let isolated = IsolatedDesktop::create().unwrap();
    let lines: [&[&str]; 5] = [
        &["--hook", "stop"],
        &[
            "--hook",
            "codex-notify",
            r#"{"type":"agent-turn-complete"}"#,
        ],
        &["--hook", "coffee-break"],
        &["--hook"],
        &["--no-such-option", "--hook", "stop"],
    ];
    for (number, line) in lines.iter().enumerate() {
        let output = scratch.path(&format!("output {number}.txt"));
        let mut launch = notch().arg("--test-profile").arg(scratch.path("profile"));
        for word in *line {
            launch = launch.arg(word);
        }
        let child = launch
            .on_desktop(&isolated)
            .output_to(&output)
            .start()
            .unwrap();
        assert_eq!(
            child.wait(PATIENCE).unwrap(),
            Outcome::Exited(0),
            "{line:?}"
        );
        assert_eq!(fs::read_to_string(&output).unwrap(), "", "{line:?}");
    }
}

#[test]
fn the_mcp_server_ends_with_its_input_and_prints_nothing_unasked() {
    // A child of the harness has no input, so the server sees the end of
    // it at once. Its output belongs to the protocol: not a word on it
    // that was not asked for.
    let scratch = Scratch::new("mcp");
    let isolated = IsolatedDesktop::create().unwrap();
    let output = scratch.path("output.txt");

    let child = notch()
        .arg("--test-profile")
        .arg(scratch.path("profile"))
        .arg("--mcp")
        .on_desktop(&isolated)
        .output_to(&output)
        .start()
        .unwrap();
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));
    assert_eq!(fs::read_to_string(&output).unwrap(), "");
}

#[test]
fn a_hanging_child_is_stopped_at_the_timeout() {
    let isolated = IsolatedDesktop::create().unwrap();
    let child = start_idle(&isolated);
    let observer = child.observer().unwrap();

    let started = Instant::now();
    assert_eq!(child.wait(SHORT).unwrap(), Outcome::TimedOut);
    let waited = started.elapsed();

    assert!(waited >= SHORT, "gave up after {waited:?}");
    // Far sooner than the child would have ended by itself.
    assert!(waited < PATIENCE / 2, "took {waited:?}");
    assert!(observer.is_gone_within(Duration::ZERO).unwrap());
}

#[test]
fn a_child_is_gone_once_its_owner_is_dropped() {
    let isolated = IsolatedDesktop::create().unwrap();
    let child = start_idle(&isolated);
    let observer = child.observer().unwrap();
    assert!(!observer.is_gone_within(SHORT).unwrap());

    drop(child);
    assert!(observer.is_gone_within(Duration::ZERO).unwrap());
}

#[test]
fn a_child_does_not_survive_a_panic_in_its_owner() {
    let isolated = IsolatedDesktop::create().unwrap();
    let mut observer = None;

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let child = start_idle(&isolated);
        observer = Some(child.observer().unwrap());
        panic!("raised while a child runs, on purpose");
    }));

    assert!(outcome.is_err());
    assert!(observer.unwrap().is_gone_within(Duration::ZERO).unwrap());
}

#[test]
fn children_get_ids_of_their_own() {
    let isolated = IsolatedDesktop::create().unwrap();
    let first = start_idle(&isolated);
    let second = start_idle(&isolated);
    assert_ne!(first.id(), second.id());
    assert_ne!(first.id(), std::process::id());
}

#[test]
fn the_render_command_saves_every_scene() {
    let scratch = Scratch::new("render");
    let isolated = IsolatedDesktop::create().unwrap();
    let dir = scratch.path("scenes");

    let child = notch()
        .arg("--render")
        .arg(&dir)
        .on_desktop(&isolated)
        .start()
        .unwrap();
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));

    let mut expected = 0;
    for scene in scenes::all() {
        for variant in scene.variants() {
            let file = dir.join(scene.file_name(&variant));
            let bytes = fs::read(&file).unwrap();
            assert_eq!(&bytes[..8], &PNG_SIGNATURE[..], "{}", file.display());
            expected += 1;
        }
    }
    assert_eq!(fs::read_dir(&dir).unwrap().count(), expected);
}
