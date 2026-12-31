//! What the command line makes a child do besides running the panel.

use std::fs;
use std::path::Path;
use std::time::Duration;

use notch::dev::desktop::{self, IsolatedDesktop};
use notch::dev::report::Report;
use notch::dev::scenes;
use notch::platform::process::Outcome;
use notch::profile::Profile;

use super::{PATIENCE, Scratch, notch};

/// For drawing every scene there is: far more than one thing, and more
/// with every page.
const RENDER_PATIENCE: Duration = Duration::from_secs(180);

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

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
