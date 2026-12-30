//! Tests that need a process of their own.
//!
//! A test program that has drawn a page of a PDF crashes or hangs inside
//! the driver of the graphics card when it ends, after all tests have
//! passed, if it also drew with Direct2D or converted sound or video. So
//! a test that draws a PDF starts this same program again for itself
//! alone, and what it finds there is what counts here.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::process::{self, Command, Output};

/// Given to the second process. It is also what tells that process that
/// it is the second one.
const ONE_TEST: &str = "--exact";
const PATIENCE: Duration = Duration::from_secs(60);

/// Runs `work` in a process that runs this one test and nothing else.
/// `test` is the full name of the calling test, as `module_path!` and the
/// name of the function give it.
pub fn alone(test: &str, work: impl FnOnce()) {
    if is_alone() {
        return work();
    }
    // The first part is the name of the crate, which the harness leaves
    // out.
    let (_, name) = test.split_once("::").unwrap();
    let ended = again(name);
    assert!(
        has_passed(&ended),
        "exit code {:#x}\n{}{}",
        ended.code,
        String::from_utf8_lossy(&ended.stdout),
        String::from_utf8_lossy(&ended.stderr)
    );
}

fn is_alone() -> bool {
    std::env::args().any(|arg| arg == ONE_TEST)
}

/// Starts this program again for one test.
fn again(name: &str) -> Output {
    let command = Command::new(std::env::current_exe().unwrap())
        .arg(name)
        .arg(ONE_TEST);
    process::run(&command, PATIENCE, &AtomicBool::new(false), &mut || {}).unwrap()
}

/// A process that went wrong after its test has passed counts as a
/// failure. So does a name that is wrong: that runs no test at all, and
/// ends well.
fn has_passed(ended: &Output) -> bool {
    ended.code == 0 && String::from_utf8_lossy(&ended.stdout).contains("ok. 1 passed;")
}

#[test]
fn the_work_is_not_done_in_the_first_process() {
    let test = concat!(
        module_path!(),
        "::the_work_is_not_done_in_the_first_process"
    );
    let mut done_here = false;
    alone(test, || done_here = true);
    assert_eq!(done_here, is_alone());
}

#[test]
fn only_one_test_that_passed_and_a_clean_end_count() {
    let ended = |code, told: &str| Output {
        code,
        stdout: told.into(),
        stderr: Vec::new(),
    };
    let passed = "test result: ok. 1 passed; 0 failed; 0 ignored;";
    assert!(has_passed(&ended(0, passed)));
    assert!(!has_passed(&ended(0xc000_0409, passed)));
    let failed = "test result: FAILED. 0 passed; 1 failed; 0 ignored;";
    assert!(!has_passed(&ended(101, failed)));
    assert!(!has_passed(&ended(0, failed)));
}

#[test]
fn a_name_that_is_no_test_does_not_pass() {
    let ended = again("there::is::no::such::test");
    assert_eq!(ended.code, 0);
    assert!(!has_passed(&ended));
}
