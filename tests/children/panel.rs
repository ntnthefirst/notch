//! The panel itself as a child: where it runs and where it refuses to.

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use notch::dev::desktop::IsolatedDesktop;
use notch::dev::guard::{EXIT_REFUSED, REFUSAL};
use notch::panel::handler::PROBE;
use notch::platform::process::{Child, Outcome};
use notch::platform::window::{self, Message, WindowId};
use notch::profile::Profile;
use notch::settings::Document;
use notch::settings::general::Mode;
use notch::settings::store;
use notch::storage::DataDir;

use super::{PATIENCE, SHORT, Scratch, notch};

/// Time between two looks at something that is about to happen.
pub const POLL: Duration = Duration::from_millis(20);

/// What the panel answers when the tooling asks what it shows.
const SHOWS_NOTHING: isize = 1;
const SHOWS_THE_NOTCH: isize = 2;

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
pub fn panel_window(desktop: &IsolatedDesktop, dir: &Path) -> WindowId {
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
pub fn close_panel(desktop: &IsolatedDesktop, panel: WindowId) {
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
