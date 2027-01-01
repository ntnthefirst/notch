use std::time::{Duration, Instant};

use super::*;
use crate::calls::port::fake::FakeCalls;
use crate::opener::fake::{FakeOpener, Opened};
use crate::pages::Want;

const WAIT: Duration = Duration::from_secs(5);

fn window(process: &str, title: &str) -> OpenWindow {
    OpenWindow {
        id: WindowId(4),
        process: process.to_owned(),
        title: title.to_owned(),
        class: String::new(),
    }
}

fn home() -> (Home, FakeOpener, FakeCalls) {
    let opener = FakeOpener::new();
    let tools = Tools {
        opener: Arc::new(opener.clone()),
    };
    (Home::connect(tools), opener, FakeCalls::new())
}

#[test]
fn an_app_with_a_window_comes_in_front_and_is_not_started() {
    let (home, opener, calls) = home();
    calls.put_windows(vec![window("Spotify.exe", "Spotify Premium")]);
    home.go_to(&AppTarget::new("SpotifyAB.SpotifyMusic_z!Spotify"), &calls);
    assert!(Home::raise(&AppTarget::new("Spotify.exe"), &calls));
    assert_eq!(opener.asked(), 0);
}

#[test]
fn an_app_without_a_window_is_started_by_its_id() {
    let (home, opener, calls) = home();
    home.go_to(&AppTarget::new("Sample.App_x!App"), &calls);
    let start = Instant::now();
    while opener.opened().is_empty() && start.elapsed() < WAIT {
        thread::yield_now();
    }
    assert_eq!(
        opener.opened(),
        [Opened::App("Sample.App_x!App".to_owned())]
    );
}

#[test]
fn a_bare_program_without_a_window_starts_nothing() {
    let (home, opener, calls) = home();
    home.go_to(&AppTarget::new("tool.exe"), &calls);
    assert_eq!(opener.asked(), 0);
}

#[test]
fn the_windows_are_listed_when_what_shows_changes() {
    let (mut home, _, calls) = home();
    calls.put_windows(vec![window("a.exe", "A")]);
    let shown = Wants::NONE.with(Want::Players);
    assert!(home.look(shown, &calls));
    assert_eq!(home.windows().len(), 1);
    calls.put_windows(Vec::new());
    assert!(!home.look(shown, &calls));
    assert_eq!(home.windows().len(), 1);
    // Hidden again: nothing is kept.
    assert!(home.look(Wants::NONE, &calls));
    assert!(home.windows().is_empty());
}
