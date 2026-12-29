//! The rules that keep a slot steady: hold, margin, urgency and grace.

use super::replay::{MIN, Replay, TICK_MS, music, quiet};
use super::*;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};

#[test]
fn a_calm_challenger_waits_out_the_hold() {
    let mut replay = Replay::new();
    assert_eq!(replay.at(0, &music()), (Topic::Music, Topic::Clock));
    let focus = Signals {
        focus_running: true,
        ..music()
    };
    // Both slots took their topic a second ago, so both hold on to it.
    assert_eq!(replay.at(SECOND_MS, &focus), (Topic::Music, Topic::Clock));
    let last_held = tuning::HOLD_MS - TICK_MS;
    assert_eq!(replay.at(last_held, &focus), (Topic::Music, Topic::Clock));
    assert_eq!(
        replay.at(tuning::HOLD_MS, &focus),
        (Topic::Focus, Topic::Music)
    );
    assert_eq!(replay.small().since_ms, tuning::HOLD_MS);
    assert_eq!((replay.small_switches, replay.tile_switches), (1, 1));
}

#[test]
fn a_topic_that_was_shown_long_enough_gives_way_at_once() {
    let mut replay = Replay::new();
    replay.at(0, &music());
    let call = Signals {
        call_active: true,
        ..music()
    };
    assert_eq!(replay.at(MINUTE_MS, &call), (Topic::Call, Topic::Music));
}

#[test]
fn a_challenger_inside_the_margin_does_not_take_over() {
    let mut replay = Replay::new();
    replay.at(0, &music());
    let meeting_in = |minutes: i64| Signals {
        meeting_in_ms: Some(minutes * MIN),
        ..music()
    };
    // In eight minutes the meeting scores just above music.
    let close = meeting_in(8);
    let lead = close.rating(Topic::Meeting).unwrap().score - tuning::SCORE_MUSIC_PLAYING;
    assert!((1..=tuning::SWITCH_MARGIN).contains(&lead), "lead {lead}");
    assert_eq!(replay.at(MINUTE_MS, &close), (Topic::Music, Topic::Meeting));
    assert_eq!(
        replay.at(2 * MINUTE_MS, &close),
        (Topic::Music, Topic::Meeting)
    );
    assert_eq!(
        replay.at(3 * MINUTE_MS, &meeting_in(7)),
        (Topic::Meeting, Topic::Music)
    );
    assert_eq!(replay.small_switches, 1);
}

#[test]
fn an_urgent_challenger_takes_over_at_once() {
    let mut replay = Replay::new();
    replay.at(0, &music());
    let question = Signals {
        question_waiting: true,
        ..music()
    };
    // The question skips the hold. Music, pushed out of the small notch, is
    // calm and waits until the tile has shown the clock long enough.
    assert_eq!(
        replay.at(TICK_MS, &question),
        (Topic::Question, Topic::Clock)
    );
    assert_eq!(
        replay.at(tuning::HOLD_MS, &question),
        (Topic::Question, Topic::Music)
    );
}

#[test]
fn a_meeting_interrupts_a_call_the_moment_it_is_due() {
    let mut replay = Replay::new();
    let call_with_meeting = |starts_in: i64| Signals {
        call_active: true,
        meeting_in_ms: Some(starts_in),
        ..quiet()
    };
    let before = call_with_meeting(2 * MIN + TICK_MS as i64);
    assert_eq!(replay.at(0, &before), (Topic::Call, Topic::Meeting));
    let due = call_with_meeting(2 * MIN);
    assert_eq!(replay.at(TICK_MS, &due), (Topic::Meeting, Topic::Call));
}

#[test]
fn an_urgent_challenger_leaves_a_higher_topic_alone() {
    let mut replay = Replay::new();
    let question = Signals {
        question_waiting: true,
        ..music()
    };
    replay.at(0, &question);
    let meeting_too = Signals {
        meeting_in_ms: Some(MIN),
        ..question
    };
    assert_eq!(
        replay.at(TICK_MS, &meeting_too),
        (Topic::Question, Topic::Meeting)
    );
}

#[test]
fn an_answered_question_leaves_at_once() {
    let mut replay = Replay::new();
    let question = Signals {
        question_waiting: true,
        ..music()
    };
    assert_eq!(replay.at(0, &question), (Topic::Question, Topic::Music));
    assert_eq!(replay.at(TICK_MS, &music()), (Topic::Music, Topic::Clock));
}

#[test]
fn music_bridges_the_silence_between_two_tracks() {
    let mut replay = Replay::new();
    replay.at(0, &music());
    let gap_start = 10 * SECOND_MS;
    assert_eq!(replay.at(gap_start, &quiet()), (Topic::Music, Topic::Clock));
    assert!(replay.small().is_bridging());
    assert_eq!(replay.small().gone_since_ms, Some(gap_start));
    let back = gap_start + SECOND_MS;
    assert_eq!(replay.at(back, &music()), (Topic::Music, Topic::Clock));
    assert!(!replay.small().is_bridging());
    assert_eq!(replay.small().since_ms, 0);
    assert_eq!(replay.small_switches, 0);
}

#[test]
fn music_that_stays_away_makes_room_after_the_grace() {
    let mut replay = Replay::new();
    replay.at(0, &music());
    let gap_start = 10 * SECOND_MS;
    replay.at(gap_start, &quiet());
    let last_bridged = gap_start + tuning::DROPOUT_GRACE_MS - TICK_MS;
    assert_eq!(replay.at(last_bridged, &quiet()).0, Topic::Music);
    let gone = gap_start + tuning::DROPOUT_GRACE_MS;
    assert_eq!(replay.at(gone, &quiet()), (Topic::Clock, Topic::Clock));
}

#[test]
fn a_calm_topic_waits_for_a_bridged_gap_and_an_urgent_one_does_not() {
    let call = Signals {
        call_active: true,
        ..music()
    };
    let hung_up = 10 * SECOND_MS;

    let mut calm = Replay::new();
    calm.at(0, &call);
    assert_eq!(calm.at(hung_up, &music()), (Topic::Call, Topic::Music));
    let gone = hung_up + tuning::DROPOUT_GRACE_MS;
    assert_eq!(calm.at(gone, &music()), (Topic::Music, Topic::Clock));

    let mut urgent = Replay::new();
    urgent.at(0, &call);
    let question = Signals {
        question_waiting: true,
        ..music()
    };
    assert_eq!(
        urgent.at(hung_up, &question),
        (Topic::Question, Topic::Music)
    );
}

#[test]
fn the_host_is_told_when_to_look_again() {
    let mut replay = Replay::new();
    replay.at(0, &music());
    assert_eq!(replay.shown.unwrap().recheck_at_ms(), None);

    // A calm challenger waits for the hold, in both slots.
    let focus = Signals {
        focus_running: true,
        ..music()
    };
    replay.at(SECOND_MS, &focus);
    assert_eq!(replay.small().recheck_at_ms, Some(tuning::HOLD_MS));
    assert_eq!(replay.shown.unwrap().recheck_at_ms(), Some(tuning::HOLD_MS));
    replay.at(tuning::HOLD_MS, &focus);
    assert_eq!(replay.shown.unwrap().recheck_at_ms(), None);

    // A challenger inside the margin is not waiting for anything.
    let meeting = Signals {
        meeting_in_ms: Some(6 * MIN + 30 * SECOND_MS as i64),
        ..focus
    };
    assert_eq!(
        replay.at(MINUTE_MS, &meeting),
        (Topic::Focus, Topic::Meeting)
    );
    assert_eq!(replay.shown.unwrap().recheck_at_ms(), None);

    // A gap is bridged until the grace is over.
    let silence = Signals {
        focus_running: true,
        ..quiet()
    };
    replay.at(2 * MINUTE_MS, &focus);
    replay.at(3 * MINUTE_MS, &silence);
    assert_eq!(
        replay.shown.unwrap().recheck_at_ms(),
        Some(3 * MINUTE_MS + tuning::DROPOUT_GRACE_MS)
    );
}
