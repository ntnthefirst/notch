//! A call that was seen before, followed from one look to the next.

use super::tests::{CHROME, MEET_TAB, RECORDER, TEAMS, cam, found, mic, record, window};
use super::*;

#[test]
fn a_browser_call_goes_on_when_another_tab_is_in_front() {
    let usage = vec![mic(CHROME, 1_000)];
    let seen = observe(None, &usage, &[window(2, "chrome.exe", MEET_TAB)]);
    assert_eq!(
        found(seen.clone()),
        Some((CallApp::Meet, true, 1_000, false, 2))
    );

    // The user reads a document in the same window. Nothing says Meet.
    let other_tab = [window(
        2,
        "chrome.exe",
        "Agenda - Google Docs - Google Chrome",
    )];
    assert_eq!(detect(&usage, &other_tab), None);
    let still = observe(seen.as_ref(), &usage, &other_tab);
    assert_eq!(
        found(still.clone()),
        Some((CallApp::Meet, true, 1_000, false, 2))
    );

    // The camera is followed along the way.
    let with_camera = vec![mic(CHROME, 1_000), cam(CHROME)];
    let filmed = observe(still.as_ref(), &with_camera, &other_tab);
    assert_eq!(found(filmed), Some((CallApp::Meet, true, 1_000, true, 2)));
}

#[test]
fn a_followed_call_moves_to_another_window_of_its_app() {
    let usage = vec![mic(CHROME, 1_000)];
    let seen = observe(None, &usage, &[window(2, "chrome.exe", MEET_TAB)]);
    let windows = [
        window(8, "msedge.exe", "News - Microsoft Edge"),
        window(9, "chrome.exe", "Inbox - Google Chrome"),
    ];
    let moved = observe(seen.as_ref(), &usage, &windows);
    assert_eq!(found(moved), Some((CallApp::Meet, true, 1_000, false, 9)));
}

#[test]
fn a_followed_call_ends_with_its_microphone_or_its_last_window() {
    let usage = vec![mic(CHROME, 1_000)];
    let other_tab = [window(2, "chrome.exe", "Inbox - Google Chrome")];
    let seen = observe(None, &usage, &[window(2, "chrome.exe", MEET_TAB)]);

    let released = vec![record(Device::Microphone, CHROME, 1_000, 60_000)];
    assert_eq!(observe(seen.as_ref(), &released, &other_tab), None);

    let closed = [window(3, "explorer.exe", "Downloads")];
    assert_eq!(observe(seen.as_ref(), &usage, &closed), None);

    // Another app holding the microphone does not keep it alive either.
    let recorder = vec![mic(RECORDER, 1_000)];
    assert_eq!(observe(seen.as_ref(), &recorder, &other_tab), None);
}

#[test]
fn a_later_call_takes_over_from_a_followed_one() {
    let other_tab = window(2, "chrome.exe", "Inbox - Google Chrome");
    let teams = window(5, "ms-teams.exe", "Stand-up | Microsoft Teams");
    let seen = observe(
        None,
        &[mic(CHROME, 1_000)],
        &[window(2, "chrome.exe", MEET_TAB)],
    );
    let windows = [other_tab, teams];

    let later = vec![mic(CHROME, 1_000), mic(TEAMS, 5_000)];
    let call = observe(seen.as_ref(), &later, &windows);
    assert_eq!(found(call), Some((CallApp::Teams, false, 5_000, false, 5)));

    // An app that was in a call all along does not push the newer one out.
    let earlier = vec![mic(CHROME, 1_000), mic(TEAMS, 400)];
    let call = observe(seen.as_ref(), &earlier, &windows);
    assert_eq!(found(call), Some((CallApp::Meet, true, 1_000, false, 2)));
}

#[test]
fn a_call_that_is_seen_again_is_taken_as_it_is_now() {
    let usage = vec![mic(TEAMS, 1_000)];
    let first = [window(5, "ms-teams.exe", "Stand-up | Microsoft Teams")];
    let seen = observe(None, &usage, &first);
    // Teams opened a second window in front of the first.
    let second = [
        window(6, "ms-teams.exe", "Chat | Microsoft Teams"),
        window(5, "ms-teams.exe", "Stand-up | Microsoft Teams"),
    ];
    let call = observe(seen.as_ref(), &usage, &second);
    assert_eq!(found(call), Some((CallApp::Teams, false, 1_000, false, 6)));
}

#[test]
fn an_app_that_takes_the_microphone_anew_keeps_its_followed_call() {
    let seen = observe(
        None,
        &[mic(CHROME, 1_000)],
        &[window(2, "chrome.exe", MEET_TAB)],
    );
    let other_tab = [window(2, "chrome.exe", "Inbox - Google Chrome")];
    let again = vec![mic(CHROME, 30_000)];
    let call = observe(seen.as_ref(), &again, &other_tab);
    assert_eq!(found(call), Some((CallApp::Meet, true, 1_000, false, 2)));
}
