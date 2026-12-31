//! A child never outlives the test that started it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use notch::dev::desktop::IsolatedDesktop;
use notch::platform::process::{Child, Outcome};

use super::{PATIENCE, SHORT, notch};

/// Starts a child that stays alive far longer than any test waits.
fn start_idle(desktop: &IsolatedDesktop) -> Child {
    notch()
        .arg("--idle")
        .on_desktop(desktop.startup_name())
        .start()
        .unwrap()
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
