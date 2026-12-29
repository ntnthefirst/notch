//! An animated value: the presets keep their promises, redirecting is
//! seamless, and it lands exactly and stays there.

use super::*;
use crate::theme::motion::{CLOSE, OPEN, PAGE, QUICK, SETTLE_DISTANCE, SETTLE_FRACTION};

/// A value on its way from `from` to `to`, started at time zero.
fn moving(from: f32, to: f32, spring: Spring) -> Animated {
    let mut value = Animated::new(from);
    value.retarget(0.0, to, spring, Pace::Full);
    value
}

/// The first three seconds, half a millisecond apart.
fn times() -> impl Iterator<Item = f64> {
    (0..=6000).map(|step| f64::from(step) / 2000.0)
}

#[test]
fn opening_overshoots_by_a_hair_and_no_more() {
    let value = moving(0.0, 100.0, OPEN);
    let (peak_at, peak) =
        times()
            .map(|t| (t, value.sample(t).value))
            .fold(
                (0.0, 0.0),
                |best, now| if now.1 > best.1 { now } else { best },
            );
    let overshoot = f64::from(peak - 100.0) / 100.0;

    // What the damping ratio promises, from the textbook.
    let zeta = f64::from(OPEN.damping);
    let root = (1.0 - zeta * zeta).sqrt();
    let promised = (-zeta * std::f64::consts::PI / root).exp();
    assert!(
        (overshoot - promised).abs() < 1e-4,
        "{overshoot} against {promised}"
    );
    assert!(
        (0.005..0.03).contains(&overshoot),
        "overshoot of {overshoot}"
    );

    let swing = TAU / f64::from(OPEN.response) * root;
    assert!((peak_at - std::f64::consts::PI / swing).abs() < 0.001);
}

#[test]
fn closing_and_quick_feedback_never_overshoot() {
    for spring in [CLOSE, QUICK, PAGE] {
        for (from, to) in [(208.0, 32.0), (32.0, 208.0), (1.0, 0.0), (-50.0, 50.0)] {
            let value = moving(from, to, spring);
            let (low, high) = if from < to { (from, to) } else { (to, from) };
            let mut left = (from - to).abs();
            for t in times() {
                let now = value.sample(t).value;
                assert!((low..=high).contains(&now), "{spring:?}: {now} at {t}");
                let still = (now - to).abs();
                assert!(still <= left, "{spring:?} moves back at {t}");
                left = still;
            }
            assert_eq!(left, 0.0);
        }
    }
}

#[test]
fn closing_does_not_overshoot_when_thrown_the_other_way() {
    for spring in [CLOSE, QUICK, PAGE] {
        let mut value = Animated::new(120.0);
        // Moving away from the target at speed, as an interrupted opening is.
        value.launch(0.0, 900.0, 32.0, spring, Pace::Full);
        let furthest = times().map(|t| value.sample(t).value).fold(0.0, f32::max);
        assert!(furthest > 120.0, "the speed it had is kept");
        assert!(times().all(|t| value.sample(t).value >= 32.0));
    }
}

#[test]
fn an_opening_interrupted_at_any_moment_closes_without_overshoot() {
    for interrupt in (1..=80).map(|step| f64::from(step) * 0.01) {
        let mut value = moving(32.0, 208.0, OPEN);
        value.retarget(interrupt, 32.0, CLOSE, Pace::Full);
        let lowest = times()
            .map(|t| value.sample(interrupt + t).value)
            .fold(f32::MAX, f32::min);
        assert_eq!(lowest, 32.0, "interrupted at {interrupt}");
    }
}

#[test]
fn redirecting_keeps_position_and_velocity() {
    for interrupt in [0.0, 0.004, 0.05, 0.1, 0.2, 0.26, 0.33, 0.5] {
        let mut value = moving(0.0, 500.0, OPEN);
        let before = value.sample(interrupt);
        value.retarget(interrupt, -40.0, CLOSE, Pace::Full);
        let after = value.sample(interrupt);
        assert!(
            (after.value - before.value).abs() < 1e-4,
            "jump at {interrupt}"
        );
        assert!(
            (after.velocity - before.velocity).abs() < 1e-2,
            "jolt at {interrupt}"
        );

        // Nor is there a jump an instant later.
        let soon = value.sample(interrupt + 1.0e-6);
        assert!((soon.value - before.value).abs() < 1e-2);
        assert!((soon.velocity - before.velocity).abs() < 1.0);
    }
}

#[test]
fn redirecting_to_the_same_place_does_not_change_the_path() {
    let plain = moving(0.0, 500.0, OPEN);
    let mut nudged = plain;
    // Once per frame at an uneven rate, as a host that keeps asking would.
    let mut at = 0.0;
    let mut compared = 0;
    for frame in 0..60 {
        at += if frame % 3 == 0 { 0.0069 } else { 0.0167 };
        nudged.retarget(at, 500.0, OPEN, Pace::Full);
        let (a, b) = (plain.sample(at), nudged.sample(at));
        if (a.value - 500.0).abs() < 1.0 && a.velocity.abs() < 20.0 {
            // About to land, where the two may snap a frame apart.
            break;
        }
        assert!((a.value - b.value).abs() < 1e-3, "drift at {at}");
        assert!((a.velocity - b.velocity).abs() < 1e-2, "drift at {at}");
        compared += 1;
    }
    assert!(compared > 20, "only {compared} frames compared");
}

#[test]
fn launching_replaces_the_velocity_and_keeps_the_position() {
    let mut value = moving(0.0, 500.0, OPEN);
    let before = value.sample(0.1);
    value.launch(0.1, -750.0, 0.0, PAGE, Pace::Full);
    let after = value.sample(0.1);
    assert!((after.value - before.value).abs() < 1e-4);
    assert_eq!(after.velocity, -750.0);
    assert_eq!(value.target(), 0.0);
}

#[test]
fn it_lands_exactly_and_stays_there() {
    let value = moving(32.0, 208.0, OPEN);
    let landed = times().find(|&t| value.is_settled(t)).unwrap();
    assert!((0.2..1.5).contains(&landed), "landed after {landed} s");

    let last = value.sample(landed - 0.0005);
    assert!(!value.is_settled(landed - 0.0005));
    assert!(
        (last.value - 208.0).abs() <= 2.0 * SETTLE_DISTANCE,
        "a visible snap"
    );

    let later = times().map(|t| landed + t).chain([1.0e4, 1.0e9, f64::MAX]);
    for t in later {
        assert!(value.is_settled(t), "moving again at {t}");
        let sample = value.sample(t);
        assert_eq!((sample.value, sample.velocity), (208.0, 0.0));
    }
}

#[test]
fn a_finer_precision_takes_longer_to_land() {
    let coarse = moving(0.0, 1.0, QUICK);
    let fine = moving(0.0, 1.0, QUICK).with_precision(SETTLE_FRACTION);
    let landing = |value: &Animated| times().find(|&t| value.is_settled(t)).unwrap();
    assert!(landing(&fine) > landing(&coarse));
    // A nonsensical precision still lets the value land.
    let broken = moving(0.0, 1.0, QUICK).with_precision(f32::NAN);
    assert!(broken.is_settled(10.0));
    let negative = moving(0.0, 1.0, QUICK).with_precision(-1.0);
    assert!(negative.is_settled(10.0));
}

#[test]
fn odd_times_are_harmless() {
    let value = moving(32.0, 208.0, OPEN);
    for t in [-5.0, f64::NEG_INFINITY, f64::NAN, 0.0, 1.0e-300] {
        assert_eq!(value.sample(t).value, 32.0, "at {t}");
        assert!(!value.is_settled(t));
    }
    for t in [1.0e9, f64::MAX, f64::INFINITY] {
        assert_eq!(value.sample(t).value, 208.0, "at {t}");
    }
    // Started on a broken clock, it does not hang in the air.
    for now in [f64::NAN, f64::INFINITY] {
        let mut value = Animated::new(32.0);
        value.retarget(now, 208.0, OPEN, Pace::Full);
        assert!(value.is_settled(0.0));
        assert_eq!(value.sample(0.0).value, 208.0);
    }
}

#[test]
fn broken_numbers_do_not_get_in() {
    let mut value = Animated::new(f32::NAN);
    assert_eq!(value.sample(0.0).value, 0.0);
    value.retarget(0.0, f32::INFINITY, OPEN, Pace::Full);
    assert_eq!(value.target(), 0.0);
    // A broken speed counts as none: the value still sets off from rest.
    value.launch(0.0, f32::NAN, 10.0, OPEN, Pace::Full);
    let start = value.sample(0.0);
    assert_eq!((start.value, start.velocity), (0.0, 0.0));
    assert!(!value.is_settled(0.0));
    value.set(f32::NEG_INFINITY);
    assert_eq!(value.sample(0.0).value, 0.0);
}

#[test]
fn at_a_reduced_pace_everything_jumps() {
    let mut value = Animated::new(32.0);
    value.retarget(1.0, 208.0, OPEN, Pace::Reduced);
    assert!(value.is_settled(1.0));
    assert_eq!(value.sample(1.0).value, 208.0);

    // Also when the setting changes in mid-flight.
    let mut value = moving(32.0, 208.0, OPEN);
    value.retarget(0.1, 32.0, CLOSE, Pace::Reduced);
    let sample = value.sample(0.1);
    assert_eq!((sample.value, sample.velocity), (32.0, 0.0));

    value.launch(0.2, 4000.0, 500.0, PAGE, Pace::Reduced);
    let sample = value.sample(0.2);
    assert_eq!((sample.value, sample.velocity), (500.0, 0.0));
    assert!(value.is_settled(0.2));
}

#[test]
fn a_value_at_rest_stays_put() {
    let mut value = Animated::new(7.0);
    assert!(value.is_settled(0.0));
    assert_eq!(value.target(), 7.0);
    assert_eq!(value.sample(123.0).value, 7.0);

    value = moving(7.0, 90.0, OPEN);
    value.set(12.0);
    assert!(value.is_settled(0.01));
    let sample = value.sample(0.01);
    assert_eq!((sample.value, sample.velocity), (12.0, 0.0));
}

#[test]
fn the_same_questions_get_the_same_answers() {
    let bits = |sample: Sample| (sample.value.to_bits(), sample.velocity.to_bits());
    let build = || {
        let mut value = moving(32.0, 208.0, OPEN);
        value.retarget(0.07, 32.0, CLOSE, Pace::Full);
        value.launch(0.11, 300.0, 400.0, PAGE, Pace::Full);
        value
    };
    let (first, second) = (build(), build());
    let forwards: Vec<_> = times().map(|t| bits(first.sample(0.11 + t))).collect();
    // Asked in the opposite order, and only now and then.
    let mut backwards: Vec<_> = times()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|t| bits(second.sample(0.11 + t)))
        .collect();
    backwards.reverse();
    assert_eq!(forwards, backwards);
    assert_eq!(bits(first.sample(0.5)), bits(first.sample(0.5)));
}
