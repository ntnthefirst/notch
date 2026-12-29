use super::tests::{A, B, T0, added, playback, reading, timeline, track};
use super::*;
use crate::media::controls::{Command, Control, Controls};
use crate::media::report::{Playback, Snapshot, Status, Update};
use crate::media::timeline::TimelineReading;
use crate::theme::media as tuning;

const SEEK_TO: u64 = 120_000;

/// One session that plays, ten seconds into a track of 200 seconds.
fn playing() -> Media {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    media
}

fn seek(position_ms: u64) -> Command {
    Command::Seek { position_ms }
}

fn with_controls(controls: Controls) -> Update {
    Update::Playback {
        id: A,
        playback: Playback {
            controls,
            ..playback(Status::Playing)
        },
    }
}

#[test]
fn a_drag_starts_where_the_session_is() {
    let mut media = playing();
    assert_eq!(media.scrub(), None);
    assert!(media.begin_scrub(A, T0 + 2_000));
    let scrub = Scrub {
        session: A,
        position_ms: 12_000,
    };
    assert_eq!(media.scrub(), Some(scrub));
    // The bar stays under the finger while the music plays on.
    assert_eq!(media.position_ms(A, T0 + 9_000), Some(12_000));
    assert_eq!(
        media.session(A).unwrap().position_ms(T0 + 9_000),
        Some(19_000)
    );
}

#[test]
fn the_bar_follows_the_drag_within_what_can_be_reached() {
    let mut media = playing();
    media.begin_scrub(A, T0);
    assert!(media.scrub_to(50_000));
    assert_eq!(media.position_ms(A, T0 + 100), Some(50_000));
    assert!(!media.scrub_to(50_000), "it did not move");
    assert!(media.scrub_to(999_999));
    assert_eq!(media.position_ms(A, T0 + 200), Some(200_000));
    assert!(!media.scrub_to(u64::MAX));
    assert!(media.scrub_to(0));
    assert_eq!(media.position_ms(A, T0 + 300), Some(0));
}

#[test]
fn a_drag_respects_a_narrower_seek_range() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    let narrow = TimelineReading {
        min_seek_ms: 30_000,
        max_seek_ms: 60_000,
        ..reading(10_000, 200_000)
    };
    let update = Update::Timeline {
        id: A,
        timeline: narrow,
    };
    media.apply(update, T0);
    assert!(media.begin_scrub(A, T0));
    assert_eq!(media.position_ms(A, T0), Some(30_000));
    media.scrub_to(150_000);
    assert_eq!(media.end_scrub(T0 + 10), Some((A, seek(60_000))));
}

#[test]
fn letting_go_sends_one_seek_and_shows_it_at_once() {
    let mut media = playing();
    media.begin_scrub(A, T0);
    media.scrub_to(SEEK_TO);
    let let_go = T0 + 3_000;
    assert_eq!(media.end_scrub(let_go), Some((A, seek(SEEK_TO))));
    assert_eq!(media.scrub(), None);
    assert_eq!(media.end_scrub(let_go), None, "there is no drag any more");

    // The app has not answered yet. The bar does not jump back.
    assert_eq!(media.position_ms(A, let_go), Some(SEEK_TO));
    assert_eq!(media.position_ms(A, let_go + 500), Some(SEEK_TO + 500));
}

#[test]
fn a_cancelled_drag_sends_nothing() {
    let mut media = playing();
    media.begin_scrub(A, T0);
    media.scrub_to(SEEK_TO);
    assert!(media.cancel_scrub());
    assert!(!media.cancel_scrub());
    assert_eq!(media.scrub(), None);
    assert_eq!(media.position_ms(A, T0 + 1_000), Some(11_000));
    assert_eq!(media.end_scrub(T0 + 1_000), None);
    assert!(!media.scrub_to(5));
}

#[test]
fn a_session_that_cannot_seek_cannot_be_dragged() {
    let mut media = playing();
    assert!(!media.begin_scrub(B, T0), "no such session");

    let no_seek: Controls = [Control::Play, Control::Pause].into_iter().collect();
    media.apply(with_controls(no_seek), T0);
    assert!(!media.begin_scrub(A, T0));
    assert_eq!(media.seek(A, SEEK_TO, T0), None);

    let mut live = Media::new();
    let stream = Snapshot {
        id: A,
        app_id: "radio.exe".to_owned(),
        track: track("Live"),
        playback: playback(Status::Playing),
        timeline: Some(reading(5_000, 0)),
    };
    live.apply(Update::Added(Box::new(stream)), T0);
    assert!(!live.begin_scrub(A, T0));

    let mut bare = Media::new();
    let nothing = Snapshot {
        id: A,
        app_id: "bare.exe".to_owned(),
        track: track("Bare"),
        playback: playback(Status::Playing),
        timeline: None,
    };
    bare.apply(Update::Added(Box::new(nothing)), T0);
    assert!(!bare.begin_scrub(A, T0));
    assert_eq!(bare.scrub(), None);
}

#[test]
fn a_failed_start_leaves_a_running_drag_alone() {
    let mut media = playing();
    media.begin_scrub(A, T0);
    media.scrub_to(SEEK_TO);
    assert!(!media.begin_scrub(B, T0));
    assert_eq!(media.position_ms(A, T0), Some(SEEK_TO));
}

#[test]
fn a_report_from_before_the_seek_does_not_pull_the_bar_back() {
    let mut media = playing();
    let asked = T0 + 3_000;
    assert_eq!(media.seek(A, SEEK_TO, asked), Some(seek(SEEK_TO)));
    // Sent by the app just before it handled the seek.
    media.apply(timeline(A, 13_100), asked + 100);
    assert_eq!(media.position_ms(A, asked + 200), Some(SEEK_TO + 200));
}

#[test]
fn a_report_near_the_asked_position_confirms_the_seek() {
    let mut media = playing();
    let asked = T0 + 3_000;
    media.seek(A, SEEK_TO, asked);
    // The app landed a little off, as apps that snap to a key frame do.
    media.apply(timeline(A, SEEK_TO - 700), asked + 300);
    assert_eq!(media.position_ms(A, asked + 300), Some(SEEK_TO - 700));
    // From here on the app's own reports count, also far ones.
    media.apply(timeline(A, 40_000), asked + 400);
    assert_eq!(media.position_ms(A, asked + 400), Some(40_000));
}

#[test]
fn a_seek_the_app_ignores_gives_way_to_what_it_reports() {
    let mut media = playing();
    let asked = T0 + 3_000;
    media.seek(A, SEEK_TO, asked);
    media.apply(timeline(A, 13_500), asked + 500);

    let just_before = asked + tuning::SEEK_SETTLE_MS - 1;
    assert_eq!(
        media.position_ms(A, just_before),
        Some(SEEK_TO + tuning::SEEK_SETTLE_MS - 1)
    );
    let after = asked + tuning::SEEK_SETTLE_MS;
    assert_eq!(
        media.position_ms(A, after),
        Some(13_500 + tuning::SEEK_SETTLE_MS - 500)
    );
    // A late report is taken as it is, and clears the old request.
    media.apply(timeline(A, 16_000), after + 1_000);
    assert_eq!(media.position_ms(A, after + 1_000), Some(16_000));
}

#[test]
fn pausing_right_after_a_seek_stops_at_the_asked_position() {
    let mut media = playing();
    let asked = T0 + 3_000;
    media.seek(A, SEEK_TO, asked);
    let paused = Update::Playback {
        id: A,
        playback: playback(Status::Paused),
    };
    media.apply(paused, asked + 400);
    assert_eq!(media.position_ms(A, asked + 1_500), Some(SEEK_TO + 400));
}

#[test]
fn a_seek_is_brought_within_reach() {
    let mut media = playing();
    assert_eq!(media.seek(A, 5_000_000, T0), Some(seek(200_000)));
    assert_eq!(media.position_ms(A, T0 + 50), Some(200_000));
    assert_eq!(media.seek(B, 5, T0), None);
}

#[test]
fn a_new_track_ends_the_drag() {
    let mut media = playing();
    media.begin_scrub(A, T0);
    media.scrub_to(SEEK_TO);
    // Fresh timeline first, so the session could still seek.
    media.apply(timeline(A, 0), T0 + 1_000);
    assert!(media.scrub().is_some());
    let next = Update::Track {
        id: A,
        track: track("Second"),
    };
    let change = media.apply(next, T0 + 1_010);
    assert!(change.track_changed);
    assert_eq!(media.scrub(), None);
    assert_eq!(media.end_scrub(T0 + 1_020), None);
}

#[test]
fn a_new_track_drops_a_seek_that_was_not_confirmed() {
    let mut media = playing();
    media.apply(timeline(A, 10_500), T0 + 500);
    media.seek(A, SEEK_TO, T0 + 600);
    let next = Update::Track {
        id: A,
        track: track("Second"),
    };
    media.apply(next, T0 + 700);
    assert_eq!(media.position_ms(A, T0 + 700), Some(10_700));
}

#[test]
fn the_drag_ends_when_its_session_goes_or_can_no_longer_seek() {
    let mut media = playing();
    media.begin_scrub(A, T0);
    let change = media.apply(Update::Removed(A), T0 + 10);
    assert!(change.changed);
    assert_eq!(media.scrub(), None);

    let mut media = playing();
    media.begin_scrub(A, T0);
    media.apply(with_controls(Controls::NONE), T0 + 10);
    assert_eq!(media.scrub(), None);
}

#[test]
fn the_drag_stays_within_a_range_that_shrinks() {
    let mut media = playing();
    media.begin_scrub(A, T0);
    media.scrub_to(180_000);
    let shorter = Update::Timeline {
        id: A,
        timeline: reading(10_000, 90_000),
    };
    assert!(media.apply(shorter, T0 + 10).changed);
    assert_eq!(media.position_ms(A, T0 + 10), Some(90_000));
}

#[test]
fn a_drag_on_one_session_leaves_the_others_alone() {
    let mut media = playing();
    media.apply(added(B, Status::Playing), T0);
    media.begin_scrub(A, T0);
    media.scrub_to(SEEK_TO);
    assert_eq!(media.position_ms(B, T0 + 1_000), Some(11_000));
    // News about the other session does not touch the drag.
    let next = Update::Track {
        id: B,
        track: track("Second"),
    };
    assert!(media.apply(next, T0 + 20).track_changed);
    media.apply(Update::Removed(B), T0 + 30);
    assert_eq!(media.position_ms(A, T0 + 40), Some(SEEK_TO));
}
