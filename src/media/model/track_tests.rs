use super::tests::{
    A, CHANGED, NEW_TRACK, T0, added, playback, reading, status, timeline, titled, track,
};
use super::*;
use crate::media::controls::{Command, Control};
use crate::media::report::{ArtworkId, Playback, Snapshot, Status, Track};
use crate::media::timeline::TimelineReading;

#[test]
fn a_new_piece_is_told_apart_from_a_new_picture() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);

    assert_eq!(media.apply(titled(A, "First"), T0 + 10), Change::NONE);
    let with_picture = Track {
        artwork: Some(ArtworkId(5)),
        ..track("First")
    };
    let picture = Update::Track {
        id: A,
        track: with_picture.clone(),
    };
    assert_eq!(media.apply(picture, T0 + 20), CHANGED);
    assert_eq!(media.session(A).unwrap().track(), &with_picture);
    assert_eq!(media.session(A).unwrap().active_ms(), T0);

    assert_eq!(media.apply(titled(A, "Second"), T0 + 30), NEW_TRACK);
    assert_eq!(media.session(A).unwrap().active_ms(), T0 + 30);
}

#[test]
fn the_blank_moment_between_tracks_is_not_a_track() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    let blank = || Update::Track {
        id: A,
        track: Track::default(),
    };

    assert_eq!(media.apply(blank(), T0 + 10), CHANGED);
    assert!(media.session(A).unwrap().track().is_blank());
    // The same piece again after the gap: nothing new.
    assert_eq!(media.apply(titled(A, "First"), T0 + 20), CHANGED);
    // Another piece after a gap: one change, when its name arrives.
    assert_eq!(media.apply(blank(), T0 + 30), CHANGED);
    assert_eq!(media.apply(titled(A, "Second"), T0 + 40), NEW_TRACK);
}

#[test]
fn a_session_that_gets_its_first_name_has_a_new_piece() {
    let mut media = Media::new();
    let nameless = Snapshot {
        id: A,
        app_id: "browser".to_owned(),
        track: Track::default(),
        playback: playback(Status::Playing),
        timeline: None,
    };
    media.apply(Update::Added(Box::new(nameless)), T0);
    assert_eq!(media.apply(titled(A, "Video"), T0 + 400), NEW_TRACK);
}

#[test]
fn an_old_timeline_goes_with_the_old_track() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    let later = T0 + 90_000;
    assert_eq!(media.apply(titled(A, "Second"), later), NEW_TRACK);
    assert!(media.session(A).unwrap().timeline().is_none());
    assert_eq!(media.position_ms(A, later), None);

    assert_eq!(media.apply(timeline(A, 0), later + 30), CHANGED);
    assert_eq!(media.position_ms(A, later + 1_030), Some(1_000));
}

#[test]
fn a_timeline_that_came_just_before_the_track_belongs_to_it() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    let later = T0 + 90_000;
    media.apply(timeline(A, 0), later);
    assert_eq!(media.apply(titled(A, "Second"), later + 40), NEW_TRACK);
    assert_eq!(media.position_ms(A, later + 1_000), Some(1_000));
}

#[test]
fn a_playing_session_moves_on_and_a_paused_one_waits() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    assert_eq!(media.position_ms(A, T0), Some(10_000));
    assert_eq!(media.position_ms(A, T0 + 5_000), Some(15_000));

    // Paused without a new timeline: it stops where it had got to.
    media.apply(status(A, Status::Paused), T0 + 8_000);
    assert_eq!(media.position_ms(A, T0 + 8_000), Some(18_000));
    assert_eq!(media.position_ms(A, T0 + 60_000), Some(18_000));

    // Playing again: the pause is not counted.
    media.apply(status(A, Status::Playing), T0 + 100_000);
    assert_eq!(media.position_ms(A, T0 + 102_000), Some(20_000));
    assert_eq!(
        media.session(A).unwrap().position_ms(T0 + 102_000),
        Some(20_000)
    );
}

#[test]
fn a_change_of_speed_counts_from_the_moment_it_happens() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    let faster = Playback {
        rate: 2.0,
        ..playback(Status::Playing)
    };
    let update = Update::Playback {
        id: A,
        playback: faster,
    };
    assert_eq!(media.apply(update, T0 + 10_000), CHANGED);
    assert_eq!(media.position_ms(A, T0 + 10_000), Some(20_000));
    assert_eq!(media.position_ms(A, T0 + 15_000), Some(30_000));
    assert_eq!(media.session(A).unwrap().motion().rate(), 2.0);
}

#[test]
fn a_session_found_playing_counts_the_age_of_its_report() {
    let mut media = Media::new();
    let old = TimelineReading {
        age_ms: 45_000,
        ..reading(10_000, 200_000)
    };
    let snapshot = Snapshot {
        id: A,
        app_id: "player.exe".to_owned(),
        track: track("First"),
        playback: playback(Status::Playing),
        timeline: Some(old),
    };
    // The app's clock has only just started.
    media.apply(Update::Added(Box::new(snapshot)), 20);
    assert_eq!(media.position_ms(A, 20), Some(55_000));
    assert_eq!(media.position_ms(A, 1_020), Some(56_000));
}

#[test]
fn a_report_that_confirms_the_position_is_no_reason_to_draw() {
    let mut media = Media::new();
    media.apply(added(A, Status::Playing), T0);
    // One second on, the app says what was already shown, give or take.
    assert_eq!(media.apply(timeline(A, 11_000), T0 + 1_000), Change::NONE);
    assert_eq!(media.apply(timeline(A, 12_150), T0 + 2_000), Change::NONE);
    // A real jump shows.
    assert_eq!(media.apply(timeline(A, 90_000), T0 + 3_000), CHANGED);
    assert_eq!(media.position_ms(A, T0 + 3_500), Some(90_500));
    // So does another length.
    let longer = Update::Timeline {
        id: A,
        timeline: reading(91_000, 300_000),
    };
    assert_eq!(media.apply(longer, T0 + 4_000), CHANGED);
}

#[test]
fn the_play_button_sends_what_the_session_supports() {
    let with = |status: Status, controls: &[Control]| {
        let mut media = Media::new();
        let snapshot = Snapshot {
            id: A,
            app_id: "player.exe".to_owned(),
            track: track("First"),
            playback: Playback {
                controls: controls.iter().copied().collect(),
                ..playback(status)
            },
            timeline: None,
        };
        media.apply(Update::Added(Box::new(snapshot)), T0);
        media.session(A).unwrap().play_pause()
    };
    let both = [Control::Play, Control::Pause, Control::TogglePlayPause];
    assert_eq!(with(Status::Playing, &both), Some(Command::Pause));
    assert_eq!(with(Status::Paused, &both), Some(Command::Play));
    assert_eq!(with(Status::Stopped, &both), Some(Command::Play));
    let toggle = [Control::TogglePlayPause];
    assert_eq!(
        with(Status::Playing, &toggle),
        Some(Command::TogglePlayPause)
    );
    assert_eq!(
        with(Status::Paused, &toggle),
        Some(Command::TogglePlayPause)
    );
    // A session that can only be paused has no button while it is paused.
    assert_eq!(with(Status::Paused, &[Control::Pause]), None);
    assert_eq!(with(Status::Playing, &[]), None);
}
