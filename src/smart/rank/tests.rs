//! What a first look at the signals picks, without any history.

use super::*;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};

const MIN: i64 = MINUTE_MS as i64;
const NONE: Signals = Signals {
    question_waiting: false,
    meeting_in_ms: None,
    call_active: false,
    finished_job_age_ms: None,
    focus_running: false,
    music: None,
};
const PLAYING: Option<Music> = Some(Music::Playing);

fn first_look(signals: &Signals) -> (Topic, Topic) {
    let shown = rank(signals, None, 0);
    (shown.small.topic, shown.tile.topic)
}

/// One clear signal for every topic but the clock, in priority order.
fn clear_signals() -> [(Topic, Signals); 6] {
    [
        (
            Topic::Question,
            Signals {
                question_waiting: true,
                ..NONE
            },
        ),
        (
            Topic::Meeting,
            Signals {
                meeting_in_ms: Some(MIN),
                ..NONE
            },
        ),
        (
            Topic::Call,
            Signals {
                call_active: true,
                ..NONE
            },
        ),
        (
            Topic::FinishedJob,
            Signals {
                finished_job_age_ms: Some(0),
                ..NONE
            },
        ),
        (
            Topic::Focus,
            Signals {
                focus_running: true,
                ..NONE
            },
        ),
        (
            Topic::Music,
            Signals {
                music: PLAYING,
                ..NONE
            },
        ),
    ]
}

fn both(a: &Signals, b: &Signals) -> Signals {
    Signals {
        question_waiting: a.question_waiting || b.question_waiting,
        meeting_in_ms: a.meeting_in_ms.or(b.meeting_in_ms),
        call_active: a.call_active || b.call_active,
        finished_job_age_ms: a.finished_job_age_ms.or(b.finished_job_age_ms),
        focus_running: a.focus_running || b.focus_running,
        music: a.music.or(b.music),
    }
}

#[test]
fn without_signals_both_slots_show_the_clock() {
    assert_eq!(first_look(&NONE), (Topic::Clock, Topic::Clock));
}

#[test]
fn one_signal_takes_the_small_notch_and_leaves_the_clock_to_the_tile() {
    for (topic, signals) in clear_signals() {
        assert_eq!(first_look(&signals), (topic, Topic::Clock), "{topic:?}");
    }
}

#[test]
fn every_pair_of_signals_ranks_by_priority() {
    let signals = clear_signals();
    let mut pairs = 0;
    for (index, (higher, first)) in signals.iter().enumerate() {
        for (lower, second) in &signals[index + 1..] {
            let pair = both(first, second);
            assert_eq!(
                first_look(&pair),
                (*higher, *lower),
                "{higher:?} with {lower:?}"
            );
            pairs += 1;
        }
    }
    assert_eq!(pairs, 15);
}

#[test]
fn every_set_of_three_signals_shows_its_two_highest() {
    let signals = clear_signals();
    for (a, (first, one)) in signals.iter().enumerate() {
        for (b, (second, two)) in signals.iter().enumerate().skip(a + 1) {
            for (_, three) in &signals[b + 1..] {
                let all = both(&both(one, two), three);
                assert_eq!(first_look(&all), (*first, *second));
            }
        }
    }
}

/// A situation by name, with what the small notch and the tile show in it.
type Scenario = (&'static str, Signals, Topic, Topic);

fn check(scenarios: &[Scenario]) {
    for (name, signals, small, tile) in scenarios {
        assert_eq!(first_look(signals), (*small, *tile), "{name}");
    }
}

const fn meeting(minutes: i64) -> Option<i64> {
    Some(minutes * MIN)
}

const fn job(seconds: u64) -> Option<u64> {
    Some(seconds * SECOND_MS)
}

const fn paused(minutes: u64) -> Option<Music> {
    Some(Music::Paused {
        for_ms: minutes * MINUTE_MS,
    })
}

#[test]
fn a_meeting_matters_more_as_it_comes_closer() {
    #[rustfmt::skip]
    check(&[
        ("a meeting in two minutes outranks music",
            Signals { meeting_in_ms: meeting(2), music: PLAYING, ..NONE },
            Topic::Meeting, Topic::Music),
        ("a meeting in half an hour is not announced",
            Signals { meeting_in_ms: meeting(30), music: PLAYING, ..NONE },
            Topic::Music, Topic::Clock),
        ("a meeting that only just comes up stays behind music",
            Signals { meeting_in_ms: meeting(10), music: PLAYING, ..NONE },
            Topic::Music, Topic::Meeting),
        ("a meeting in five minutes outranks focus",
            Signals { meeting_in_ms: meeting(5), focus_running: true, ..NONE },
            Topic::Meeting, Topic::Focus),
        ("a meeting in five minutes waits behind a call",
            Signals { meeting_in_ms: meeting(5), call_active: true, ..NONE },
            Topic::Call, Topic::Meeting),
        ("a meeting in two minutes interrupts a call",
            Signals { meeting_in_ms: meeting(2), call_active: true, ..NONE },
            Topic::Meeting, Topic::Call),
        ("a meeting that just started is still announced",
            Signals { meeting_in_ms: meeting(-1), ..NONE },
            Topic::Meeting, Topic::Clock),
        ("a call during a started meeting is that meeting",
            Signals { meeting_in_ms: meeting(-1), call_active: true, ..NONE },
            Topic::Call, Topic::Clock),
        ("a meeting that started long ago is over",
            Signals { meeting_in_ms: meeting(-6), music: PLAYING, ..NONE },
            Topic::Music, Topic::Clock),
    ]);
}

#[test]
fn a_finished_job_matters_less_as_it_ages() {
    #[rustfmt::skip]
    check(&[
        ("a job that just finished outranks focus",
            Signals { finished_job_age_ms: job(5), focus_running: true, ..NONE },
            Topic::FinishedJob, Topic::Focus),
        ("a job that just finished waits behind a call",
            Signals { finished_job_age_ms: job(5), call_active: true, ..NONE },
            Topic::Call, Topic::FinishedJob),
        ("a job of a minute ago still outranks music",
            Signals { finished_job_age_ms: job(60), music: PLAYING, ..NONE },
            Topic::FinishedJob, Topic::Music),
        ("a job of two minutes ago is behind focus",
            Signals { finished_job_age_ms: job(120), focus_running: true, ..NONE },
            Topic::Focus, Topic::FinishedJob),
        ("a job of five minutes ago no longer outranks music",
            Signals { finished_job_age_ms: job(300), music: PLAYING, ..NONE },
            Topic::Music, Topic::FinishedJob),
        ("a job of five minutes ago is behind paused music too",
            Signals { finished_job_age_ms: job(300), music: paused(1), ..NONE },
            Topic::Music, Topic::FinishedJob),
        ("a job of five minutes ago still beats the clock",
            Signals { finished_job_age_ms: job(300), ..NONE },
            Topic::FinishedJob, Topic::Clock),
        ("a job of eleven minutes ago is gone",
            Signals { finished_job_age_ms: job(660), ..NONE },
            Topic::Clock, Topic::Clock),
    ]);
}

#[test]
fn the_calm_topics_rank_as_documented() {
    #[rustfmt::skip]
    check(&[
        ("focus outranks music",
            Signals { focus_running: true, music: PLAYING, ..NONE },
            Topic::Focus, Topic::Music),
        ("paused music still shows",
            Signals { music: paused(1), ..NONE },
            Topic::Music, Topic::Clock),
        ("music paused long ago makes room for the clock",
            Signals { music: paused(11), ..NONE },
            Topic::Clock, Topic::Clock),
        ("a question outranks everything",
            Signals { question_waiting: true, meeting_in_ms: meeting(1), call_active: true,
                finished_job_age_ms: job(0), focus_running: true, music: PLAYING },
            Topic::Question, Topic::Meeting),
    ]);
}

#[test]
fn only_a_question_and_a_meeting_that_is_due_are_urgent() {
    let urgent = |signals: Signals, topic: Topic| signals.rating(topic).map(|rating| rating.urgent);
    for (topic, signals) in clear_signals() {
        let expected = matches!(topic, Topic::Question | Topic::Meeting);
        assert_eq!(urgent(signals, topic), Some(expected), "{topic:?}");
    }
    let later = Signals {
        meeting_in_ms: Some(5 * MIN),
        ..NONE
    };
    assert_eq!(urgent(later, Topic::Meeting), Some(false));
    assert_eq!(urgent(NONE, Topic::Clock), Some(false));
}

#[test]
fn a_meeting_scores_higher_as_it_comes_closer() {
    let score = |starts_in: i64| {
        let signals = Signals {
            meeting_in_ms: Some(starts_in),
            ..NONE
        };
        signals.rating(Topic::Meeting).map(|rating| rating.score)
    };
    assert_eq!(score(11 * MIN), None);
    assert_eq!(score(10 * MIN), Some(tuning::SCORE_MEETING_FAR));
    assert_eq!(score(2 * MIN + 1), Some(tuning::SCORE_MEETING_NEAR - 1));
    assert_eq!(score(2 * MIN), Some(tuning::SCORE_MEETING_NOW));
    assert_eq!(score(0), Some(tuning::SCORE_MEETING_NOW));
    assert_eq!(score(-5 * MIN), Some(tuning::SCORE_MEETING_NOW));
    assert_eq!(score(-5 * MIN - 1), None);
    let mut previous = 0;
    for starts_in in (0..=10 * MIN).rev().step_by(1_000) {
        let now = score(starts_in).unwrap();
        assert!(now >= previous, "at {starts_in} ms: {now} after {previous}");
        previous = now;
    }
}

#[test]
fn a_finished_job_scores_lower_as_it_ages() {
    let score = |age_ms: u64| job_rating(age_ms).map(|rating| rating.score);
    assert_eq!(score(0), Some(tuning::SCORE_JOB_FRESH));
    assert_eq!(score(tuning::JOB_FRESH_MS), Some(tuning::SCORE_JOB_FRESH));
    assert_eq!(score(tuning::JOB_STALE_MS), Some(tuning::SCORE_JOB_STALE));
    assert_eq!(score(tuning::JOB_EXPIRY_MS), Some(tuning::SCORE_JOB_STALE));
    assert_eq!(score(tuning::JOB_EXPIRY_MS + 1), None);
    let mut previous = u8::MAX;
    for age_ms in (0..=tuning::JOB_EXPIRY_MS).step_by(1_000) {
        let now = score(age_ms).unwrap();
        assert!(now <= previous, "at {age_ms} ms: {now} after {previous}");
        previous = now;
    }
}

#[test]
fn a_ramp_runs_in_both_directions_and_stops_at_its_ends() {
    assert_eq!(ramp(0, (10, 20), (20, 40)), 20);
    assert_eq!(ramp(10, (10, 20), (20, 40)), 20);
    assert_eq!(ramp(15, (10, 20), (20, 40)), 30);
    assert_eq!(ramp(20, (10, 20), (20, 40)), 40);
    assert_eq!(ramp(99, (10, 20), (20, 40)), 40);
    assert_eq!(ramp(15, (20, 40), (10, 20)), 30);
    assert_eq!(ramp(15, (10, 40), (20, 20)), 30);
    // Two points at the same moment must not divide by zero.
    assert_eq!(ramp(5, (5, 10), (5, 90)), 10);
}

#[test]
fn steady_scores_are_further_apart_than_the_margin() {
    // Otherwise the margin would keep a lower topic in its slot for good.
    let mut steady = [
        tuning::SCORE_QUESTION,
        tuning::SCORE_MEETING_NOW,
        tuning::SCORE_CALL,
        tuning::SCORE_JOB_FRESH,
        tuning::SCORE_FOCUS,
        tuning::SCORE_MUSIC_PLAYING,
        tuning::SCORE_MUSIC_PAUSED,
        tuning::SCORE_JOB_STALE,
        tuning::SCORE_CLOCK,
    ];
    steady.sort_unstable();
    for pair in steady.windows(2) {
        assert!(pair[1] - pair[0] > tuning::SWITCH_MARGIN, "{pair:?}");
    }
}
