//! Whole timelines, noisy and long: the slots must not flicker.

use super::replay::{Noise, Replay, TICK_MS, music, quiet};
use super::*;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};

/// What a host sees that only calls when a signal changes or when it was
/// told to look again: every change of the slots, with its moment.
fn changes_seen_by_events(timeline: &[(u64, Signals)], end_ms: u64) -> Vec<(u64, Topic, Topic)> {
    let mut replay = Replay::new();
    let mut seen = Vec::new();
    let mut look = |replay: &mut Replay, now: u64, signals: &Signals| {
        let before = replay
            .shown
            .map(|shown| (shown.small.topic, shown.tile.topic));
        let pair = replay.at(now, signals);
        if before != Some(pair) {
            seen.push((now, pair.0, pair.1));
        }
    };
    for (index, (now, signals)) in timeline.iter().enumerate() {
        look(&mut replay, *now, signals);
        let next_event = timeline.get(index + 1).map_or(end_ms, |(next, _)| *next);
        while let Some(recheck) = replay.shown.and_then(|shown| shown.recheck_at_ms()) {
            if recheck >= next_event {
                break;
            }
            look(&mut replay, recheck, signals);
        }
    }
    seen
}

#[test]
fn waiting_for_events_shows_the_same_as_looking_all_the_time() {
    let mut noise = Noise(0x2545_f491_4f6c_dd1d);
    let (mut call_active, mut playing, mut focus_running) = (false, true, false);
    let end_ms = 10 * MINUTE_MS;
    let mut timeline = Vec::new();
    let mut every_tick = Replay::new();
    let mut seen_every_tick = Vec::new();
    for now in (0..end_ms).step_by(TICK_MS as usize) {
        let flips = [noise.percent(4), noise.percent(4), noise.percent(1)];
        call_active ^= flips[0];
        playing ^= flips[1];
        focus_running ^= flips[2];
        let signals = Signals {
            call_active,
            focus_running,
            music: playing.then_some(Music::Playing),
            ..quiet()
        };
        if now == 0 || flips.contains(&true) {
            timeline.push((now, signals));
        }
        let before = every_tick
            .shown
            .map(|shown| (shown.small.topic, shown.tile.topic));
        let pair = every_tick.at(now, &signals);
        if before != Some(pair) {
            seen_every_tick.push((now, pair.0, pair.1));
        }
    }
    assert!(seen_every_tick.len() > 50, "the timeline was too quiet");
    assert_eq!(changes_seen_by_events(&timeline, end_ms), seen_every_tick);
}

#[test]
fn signals_that_flap_faster_than_the_grace_never_switch() {
    let mut replay = Replay::new();
    let mut naive_switches = 0;
    let mut naive = Topic::Music;
    for step in 0..600 {
        let now = step * TICK_MS;
        // Half a second on, half a second off, for a minute.
        let on = (now / 500) % 2 == 0;
        let signals = if on { music() } else { quiet() };
        assert_eq!(replay.at(now, &signals).0, Topic::Music, "at {now} ms");
        let top = rank(&signals, None, now).small.topic;
        naive_switches += u32::from(top != naive);
        naive = top;
    }
    assert_eq!(replay.small_switches, 0);
    assert_eq!(replay.tile_switches, 0);
    assert!(naive_switches > 100, "the timeline was not noisy");
}

#[test]
fn a_noisy_call_and_noisy_music_switch_rarely() {
    let mut noise = Noise(0x9e37_79b9_7f4a_7c15);
    let mut replay = Replay::new();
    let (mut call_active, mut playing) = (false, true);
    let (mut naive, mut naive_switches) = (Topic::Music, 0_u64);
    let duration_ms = 10 * MINUTE_MS;
    for now in (0..duration_ms).step_by(TICK_MS as usize) {
        // Each signal flips about once every two seconds.
        call_active ^= noise.percent(5);
        playing ^= noise.percent(5);
        let signals = Signals {
            call_active,
            music: playing.then_some(Music::Playing),
            ..quiet()
        };
        replay.at(now, &signals);
        let top = rank(&signals, None, now).small.topic;
        naive_switches += u64::from(top != naive);
        naive = top;
    }
    let small = u64::from(replay.small_switches);
    let tile = u64::from(replay.tile_switches);
    assert!(naive_switches > 400, "the timeline was not noisy");
    assert!(
        small * 3 <= naive_switches && tile * 2 <= naive_switches,
        "{small} and {tile} switches against {naive_switches} without hysteresis"
    );
    // Whatever the small notch shows, it shows long enough to be read.
    assert!(
        replay.shortest_stay_ms >= tuning::DROPOUT_GRACE_MS,
        "something showed for only {} ms",
        replay.shortest_stay_ms
    );
}

#[test]
fn a_finished_job_hands_over_once_as_it_ages() {
    let mut replay = Replay::new();
    let mut small = Vec::new();
    let mut tile = Vec::new();
    for second in 0..=12 * 60 {
        let signals = Signals {
            finished_job_age_ms: Some(second * SECOND_MS),
            ..music()
        };
        let (now_small, now_tile) = replay.at(second * SECOND_MS, &signals);
        if small.last() != Some(&now_small) {
            small.push(now_small);
        }
        if tile.last() != Some(&now_tile) {
            tile.push(now_tile);
        }
    }
    assert_eq!(small, [Topic::FinishedJob, Topic::Music]);
    assert_eq!(tile, [Topic::Music, Topic::FinishedJob, Topic::Clock]);
}

#[test]
fn a_meeting_during_a_call_with_music_never_goes_back_and_forth() {
    let mut replay = Replay::new();
    let mut pairs = Vec::new();
    // From a quarter of an hour before the meeting to ten minutes into it.
    for second in 0..=25 * 60 {
        let signals = Signals {
            call_active: true,
            meeting_in_ms: Some((15 * 60 - second) * SECOND_MS as i64),
            ..music()
        };
        let pair = replay.at(second.unsigned_abs() * SECOND_MS, &signals);
        if pairs.last() != Some(&pair) {
            pairs.push(pair);
        }
    }
    assert_eq!(
        pairs,
        [
            (Topic::Call, Topic::Music),
            (Topic::Call, Topic::Meeting),
            (Topic::Meeting, Topic::Call),
            (Topic::Call, Topic::Music),
        ]
    );
}
