//! Child processes of the harness: hidden, on a desktop of their own, and
//! never outliving the test that started them.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use notch::dev::desktop::{self, IsolatedDesktop};
use notch::dev::guard::{EXIT_REFUSED, REFUSAL};
use notch::dev::report::Report;
use notch::dev::scenes;
use notch::panel::handler::PROBE;
use notch::platform::process::{Child, Command, Outcome};
use notch::platform::window::{self, Message, WindowId};
use notch::profile::Profile;
use notch::settings::Document;
use notch::settings::general::Mode;
use notch::settings::store;
use notch::storage::DataDir;

/// The dev build of the app that cargo made for these tests.
const NOTCH: &str = env!("CARGO_BIN_EXE_notch");

/// Plenty for a process that starts, does one thing and exits, also on a
/// machine that is busy with something else.
const PATIENCE: Duration = Duration::from_secs(30);

/// The same for drawing every scene there is: far more than one thing,
/// and more with every page.
const RENDER_PATIENCE: Duration = Duration::from_secs(180);

/// How long the tests let a child hang before they stop it.
const SHORT: Duration = Duration::from_millis(600);

/// Time between two looks at something that is about to happen.
const POLL: Duration = Duration::from_millis(20);

/// What the panel answers when the tooling asks what it shows.
const SHOWS_NOTHING: isize = 1;
const SHOWS_THE_NOTCH: isize = 2;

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

fn notch() -> Command {
    Command::new(NOTCH)
}

/// Starts a child that stays alive far longer than any test waits.
fn start_idle(desktop: &IsolatedDesktop) -> Child {
    notch()
        .arg("--idle")
        .on_desktop(desktop.startup_name())
        .start()
        .unwrap()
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
        .on_desktop(isolated.startup_name())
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

/// Starts the panel itself, on a profile of its own in `dir`.
fn start_panel(desktop: &IsolatedDesktop, dir: &Path) -> Child {
    notch()
        .arg("--test-profile")
        .arg(dir)
        .on_desktop(desktop.startup_name())
        .start()
        .unwrap()
}

/// The window of the panel that runs on this profile, once it is there.
fn panel_window(desktop: &IsolatedDesktop, dir: &Path) -> WindowId {
    let profile = Profile::test(dir);
    let deadline = Instant::now() + PATIENCE;
    loop {
        let found = desktop
            .run(|| window::find(profile.window_class()))
            .unwrap();
        if let Some(found) = found {
            return found;
        }
        assert!(Instant::now() < deadline, "the panel made no window");
        thread::sleep(POLL);
    }
}

/// What the panel behind this window shows, as it tells the tooling.
fn panel_state(desktop: &IsolatedDesktop, panel: WindowId) -> Option<isize> {
    desktop
        .run(|| window::send(panel, Message::App(PROBE, 0, 0)))
        .unwrap()
}

/// Closes the panel the way Windows does when the session ends.
fn close_panel(desktop: &IsolatedDesktop, panel: WindowId) {
    desktop
        .run(|| window::ask_to_close(panel))
        .unwrap()
        .unwrap();
}

#[test]
fn a_test_profile_runs_on_a_harness_desktop_until_its_window_is_closed() {
    let scratch = Scratch::new("accepted");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile = scratch.path("profile");

    let child = start_panel(&isolated, &profile);
    let panel = panel_window(&isolated, &profile);
    assert_eq!(panel_state(&isolated, panel), Some(SHOWS_NOTHING));
    // It does not leave by itself: a while later it still answers.
    thread::sleep(SHORT);
    assert_eq!(panel_state(&isolated, panel), Some(SHOWS_NOTHING));
    close_panel(&isolated, panel);
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));
}

#[test]
fn a_second_start_has_the_first_show_itself_and_leaves() {
    let scratch = Scratch::new("second");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile = scratch.path("profile");

    let first = start_panel(&isolated, &profile);
    let panel = panel_window(&isolated, &profile);
    assert_eq!(panel_state(&isolated, panel), Some(SHOWS_NOTHING));

    let second = start_panel(&isolated, &profile);
    assert_eq!(second.wait(PATIENCE).unwrap(), Outcome::Exited(0));
    let deadline = Instant::now() + PATIENCE;
    while panel_state(&isolated, panel) != Some(SHOWS_THE_NOTCH) {
        assert!(Instant::now() < deadline, "the first panel stayed hidden");
        thread::sleep(POLL);
    }

    close_panel(&isolated, panel);
    assert_eq!(first.wait(PATIENCE).unwrap(), Outcome::Exited(0));
}

#[test]
fn the_mode_in_the_settings_file_applies_from_the_start() {
    let scratch = Scratch::new("settings");
    let isolated = IsolatedDesktop::create().unwrap();
    let profile = scratch.path("profile");
    let mut document = Document::default();
    let mut settings = document.settings().clone();
    settings.general.mode = Mode::AlwaysVisible;
    document.set(settings);
    store::save(&DataDir::new(&profile), &document).unwrap();

    let child = start_panel(&isolated, &profile);
    let panel = panel_window(&isolated, &profile);
    assert_eq!(panel_state(&isolated, panel), Some(SHOWS_THE_NOTCH));
    close_panel(&isolated, panel);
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
        .on_desktop(unmarked.startup_name())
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

    let profile = scratch.path("profile");

    let child = notch()
        .arg("--test-profile")
        .arg(&profile)
        .arg("--allow-visible")
        .on_desktop(unmarked.startup_name())
        .start()
        .unwrap();
    // Not refused: the panel is up, and runs until its window is closed.
    let panel = panel_window(&unmarked, &profile);
    close_panel(&unmarked, panel);
    assert_eq!(child.wait(PATIENCE).unwrap(), Outcome::Exited(0));
}

#[test]
fn a_wrong_command_line_is_reported_on_the_error_output() {
    let scratch = Scratch::new("usage");
    let isolated = IsolatedDesktop::create().unwrap();
    let output = scratch.path("output.txt");

    let child = notch()
        .arg("--no-such-option")
        .on_desktop(isolated.startup_name())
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
            .on_desktop(isolated.startup_name())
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
        .on_desktop(isolated.startup_name())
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
    assert!(observer.is_gone_within(Duration::ZERO));
}

#[test]
fn a_child_is_gone_once_its_owner_is_dropped() {
    let isolated = IsolatedDesktop::create().unwrap();
    let child = start_idle(&isolated);
    let observer = child.observer().unwrap();
    assert!(!observer.is_gone_within(SHORT));

    drop(child);
    assert!(observer.is_gone_within(Duration::ZERO));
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
    assert!(observer.unwrap().is_gone_within(Duration::ZERO));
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
        .on_desktop(isolated.startup_name())
        .start()
        .unwrap();
    assert_eq!(child.wait(RENDER_PATIENCE).unwrap(), Outcome::Exited(0));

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
