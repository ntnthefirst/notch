use super::*;
use crate::media::controls::{Control, Controls};
use crate::media::report::{Kind, Playback, Snapshot, Status, Track};
use crate::media::timeline::TimelineReading;

pub(super) const T0: u64 = 1_000_000;
pub(super) const A: SessionId = SessionId(1);
pub(super) const B: SessionId = SessionId(2);
pub(super) const C: SessionId = SessionId(3);

pub(super) fn all_controls() -> Controls {
    Control::ALL.into_iter().collect()
}

pub(super) fn playback(status: Status) -> Playback {
    Playback {
        status,
        kind: Kind::Music,
        controls: all_controls(),
        ..Playback::default()
    }
}

pub(super) fn track(title: &str) -> Track {
    Track {
        title: title.to_owned(),
        artist: "Band".to_owned(),
        album: "Album".to_owned(),
        artwork: None,
    }
}

pub(super) fn reading(position_ms: u64, end_ms: u64) -> TimelineReading {
    TimelineReading {
        start_ms: 0,
        end_ms,
        min_seek_ms: 0,
        max_seek_ms: end_ms,
        position_ms,
        age_ms: 0,
    }
}

pub(super) fn added(id: SessionId, status: Status) -> Update {
    Update::Added(Box::new(Snapshot {
        id,
        app_id: format!("app{}.exe", id.0),
        track: track("First"),
        playback: playback(status),
        timeline: Some(reading(10_000, 200_000)),
    }))
}

pub(super) fn status(id: SessionId, status: Status) -> Update {
    Update::Playback {
        id,
        playback: playback(status),
    }
}

pub(super) fn titled(id: SessionId, title: &str) -> Update {
    Update::Track {
        id,
        track: track(title),
    }
}

pub(super) fn timeline(id: SessionId, position_ms: u64) -> Update {
    Update::Timeline {
        id,
        timeline: reading(position_ms, 200_000),
    }
}

fn current(media: &Media) -> Option<SessionId> {
    media.current().map(Session::id)
}

pub(super) const CHANGED: Change = Change {
    changed: true,
    track_changed: false,
    current_changed: false,
};
const NEW_CURRENT: Change = Change {
    changed: true,
    track_changed: false,
    current_changed: true,
};
pub(super) const NEW_TRACK: Change = Change {
    changed: true,
    track_changed: true,
    current_changed: false,
};

#[test]
fn without_sessions_there_is_nothing_to_show() {
    let media = Media::new();
    assert!(media.sessions().is_empty());
    assert_eq!(current(&media), None);
    assert_eq!(media.chosen(), None);
    assert_eq!(media.position_ms(A, T0), None);
}

#[test]
fn the_first_session_becomes_the_current_one() {
    let mut media = Media::new();
    assert_eq!(media.apply(added(A, Status::Paused), T0), NEW_CURRENT);
    let session = media.current().unwrap();
    assert_eq!(session.id(), A);
    assert_eq!(session.app_id(), "app1.exe");
    assert_eq!(session.track().title, "First");
    assert_eq!(session.playback().status, Status::Paused);
    assert_eq!(session.timeline().unwrap().duration_ms(), Some(200_000));
    assert_eq!(session.active_ms(), T0);
    assert!(!session.is_playing());
}

#[test]
fn a_session_that_plays_beats_one_that_does_not() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    // B arrives later, which would make it the most recent, but is paused.
    assert_eq!(media.apply(added(B, Status::Paused), T0 + 50), CHANGED);
    assert_eq!(current(&media), Some(A));

    assert_eq!(media.apply(status(A, Status::Paused), T0 + 100), CHANGED);
    assert_eq!(current(&media), Some(A), "the last one to stop stays");
    assert_eq!(
        media.apply(status(B, Status::Playing), T0 + 200),
        NEW_CURRENT
    );
    assert_eq!(current(&media), Some(B));
}

#[test]
fn between_equals_the_most_recently_active_wins() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    media.apply(added(B, Status::Paused), T0);
    media.apply(added(C, Status::Paused), T0);
    assert_eq!(current(&media), Some(A));

    // Two play at once: the one that started last.
    media.apply(status(B, Status::Playing), T0 + 100);
    assert_eq!(current(&media), Some(B));
    // A track change is activity too.
    assert!(media.apply(titled(A, "Second"), T0 + 200).current_changed);
    assert_eq!(current(&media), Some(A));

    // Nobody plays: the one that stopped last.
    media.apply(status(A, Status::Paused), T0 + 300);
    assert_eq!(current(&media), Some(B));
    media.apply(status(B, Status::Paused), T0 + 400);
    assert_eq!(current(&media), Some(B));
    media.apply(status(C, Status::Stopped), T0 + 500);
    assert_eq!(current(&media), Some(C));
}

#[test]
fn the_pick_of_windows_only_breaks_a_tie() {
    let mut media = Media::new();
    media.apply(added(A, Status::Paused), T0);
    media.apply(added(B, Status::Paused), T0);
    assert_eq!(current(&media), Some(A), "the earliest wins a full tie");

    let picked = media.apply(Update::SystemCurrent(Some(B)), T0 + 10);
    assert_eq!(picked, NEW_CURRENT);
    assert_eq!(current(&media), Some(B));
    let unpicked = media.apply(Update::SystemCurrent(None), T0 + 20);
    assert_eq!(unpicked, NEW_CURRENT);
    assert_eq!(current(&media), Some(A));

    // Against a session that plays, or one that was active later, the
    // pick of Windows counts for nothing.
    media.apply(Update::SystemCurrent(Some(B)), T0 + 30);
    media.apply(status(A, Status::Playing), T0 + 40);
    assert_eq!(current(&media), Some(A));
    media.apply(status(A, Status::Paused), T0 + 50);
    assert_eq!(current(&media), Some(A));
}

#[test]
fn the_choice_of_the_user_sticks() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    media.apply(added(B, Status::Paused), T0);
    assert!(media.choose(B));
    assert_eq!(media.chosen(), Some(B));
    assert_eq!(current(&media), Some(B));
    assert!(!media.choose(B), "it already is the current one");

    // Whatever the others do, the choice stays.
    media.apply(status(A, Status::Paused), T0 + 100);
    media.apply(status(A, Status::Playing), T0 + 200);
    media.apply(titled(A, "Second"), T0 + 300);
    media.apply(added(C, Status::Playing), T0 + 400);
    media.apply(Update::SystemCurrent(Some(A)), T0 + 500);
    assert_eq!(current(&media), Some(B));

    assert!(media.clear_choice());
    assert_eq!(media.chosen(), None);
    assert_eq!(current(&media), Some(C));
    assert!(!media.clear_choice());
}

#[test]
fn a_choice_ends_with_its_session() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    media.apply(added(B, Status::Paused), T0);
    assert!(!media.choose(C), "there is no such session");
    assert_eq!(media.chosen(), None);

    media.choose(B);
    assert_eq!(media.apply(Update::Removed(B), T0 + 100), NEW_CURRENT);
    assert_eq!(media.chosen(), None);
    assert_eq!(current(&media), Some(A));
    // A new session of the same app is not chosen by itself.
    media.apply(added(B, Status::Paused), T0 + 200);
    assert_eq!(current(&media), Some(A));
}

#[test]
fn the_gap_between_two_tracks_does_not_hand_over_the_slot() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    media.apply(added(B, Status::Paused), T0);
    media.apply(status(B, Status::Playing), T0 + 100);
    assert_eq!(current(&media), Some(B));

    for (at, next) in [
        (200, Status::Changing),
        (300, Status::Playing),
        (400, Status::Changing),
    ] {
        let change = media.apply(status(B, next), T0 + at);
        assert!(!change.current_changed, "{next:?}");
        assert_eq!(current(&media), Some(B));
    }
    // It never came back: now it really stopped.
    media.apply(status(B, Status::Stopped), T0 + 500);
    assert_eq!(current(&media), Some(A));
}

#[test]
fn changing_tracks_while_paused_does_not_count_as_playing() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    media.apply(added(B, Status::Paused), T0);
    media.apply(status(B, Status::Changing), T0 + 100);
    assert_eq!(current(&media), Some(A));
}

#[test]
fn updates_about_unknown_sessions_change_nothing() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    let before = media.clone();
    assert_eq!(media.apply(titled(B, "Ghost"), T0 + 10), Change::NONE);
    assert_eq!(
        media.apply(status(B, Status::Playing), T0 + 20),
        Change::NONE
    );
    assert_eq!(media.apply(timeline(B, 5), T0 + 30), Change::NONE);
    assert_eq!(media.apply(Update::Removed(B), T0 + 40), Change::NONE);
    assert_eq!(media, before);
}

#[test]
fn a_session_reported_again_is_brought_up_to_date() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    media.apply(added(B, Status::Playing), T0 + 100);
    assert_eq!(current(&media), Some(B));

    // The same facts again: nothing happens, and A does not jump ahead.
    assert_eq!(
        media.apply(added(A, Status::Playing), T0 + 200),
        Change::NONE
    );
    assert_eq!(media.sessions().len(), 2);
    assert_eq!(media.session(A).unwrap().active_ms(), T0);
    assert_eq!(current(&media), Some(B));

    let newer = Snapshot {
        id: A,
        app_id: "app1.exe".to_owned(),
        track: track("Second"),
        playback: playback(Status::Paused),
        timeline: Some(reading(500, 100_000)),
    };
    let change = media.apply(Update::Added(Box::new(newer)), T0 + 300);
    assert_eq!(change, NEW_TRACK);
    let session = media.session(A).unwrap();
    assert_eq!(session.track().title, "Second");
    assert_eq!(session.playback().status, Status::Paused);
    assert_eq!(session.position_ms(T0 + 5_000), Some(500));
}

#[test]
fn sessions_keep_the_order_they_appeared_in() {
    let mut media = Media::new();
    media.apply(added(B, Status::Paused), T0);
    media.apply(added(A, Status::Playing), T0 + 10);
    media.apply(added(C, Status::Paused), T0 + 20);
    let ids: Vec<_> = media.sessions().iter().map(Session::id).collect();
    assert_eq!(ids, [B, A, C]);

    assert_eq!(media.apply(Update::Removed(A), T0 + 30), NEW_CURRENT);
    let ids: Vec<_> = media.sessions().iter().map(Session::id).collect();
    assert_eq!(ids, [B, C]);
    assert_eq!(current(&media), Some(C));
    media.apply(Update::Removed(C), T0 + 40);
    media.apply(Update::Removed(B), T0 + 50);
    assert_eq!(current(&media), None);
}

#[test]
fn a_removed_session_is_no_longer_the_pick_of_windows() {
    let mut media = Media::new();
    media.apply(added(A, Status::Paused), T0);
    media.apply(added(B, Status::Paused), T0);
    media.apply(Update::SystemCurrent(Some(B)), T0);
    media.apply(Update::Removed(B), T0 + 10);
    // The id comes back for another session; the old pick must not
    // carry over to it.
    media.apply(added(B, Status::Paused), T0 + 10);
    media.apply(status(A, Status::Stopped), T0 + 10);
    assert_eq!(current(&media), Some(A));
}
