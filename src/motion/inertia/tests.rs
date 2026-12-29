use super::*;
use crate::theme::motion::{INERTIA_FRICTION, INERTIA_MAX_SPEED, SETTLE_DISTANCE};

/// The width of a day on the week strip.
const GRID: f32 = 44.0;

const POSITIONS: [f32; 7] = [0.0, 10.0, 21.9, 22.1, 43.0, -130.5, 1_000_010.5];
const SPEEDS: [f32; 9] = [
    0.0, 30.0, -30.0, 200.0, -200.0, 900.0, -900.0, 3000.0, -3000.0,
];

fn coast(position: f32, velocity: f32) -> Inertia {
    Inertia::release(0.0, position, velocity, GRID, Pace::Full)
}

/// Every position with every speed.
fn cases() -> impl Iterator<Item = (f32, f32)> {
    POSITIONS
        .into_iter()
        .flat_map(|position| SPEEDS.into_iter().map(move |speed| (position, speed)))
}

/// The first five seconds, a millisecond apart.
fn times() -> impl Iterator<Item = f64> {
    (0..=5000).map(|ms| f64::from(ms) / 1000.0)
}

#[test]
fn it_starts_where_the_finger_left_it_and_at_its_speed() {
    for (position, velocity) in cases() {
        let start = coast(position, velocity).sample(0.0);
        assert_eq!(start.value, position, "{position} at {velocity}");
        assert_eq!(start.velocity, velocity, "{position} at {velocity}");
    }
}

#[test]
fn the_velocity_is_the_slope_of_the_position() {
    // Far from zero a position is too coarse to measure a slope from.
    for (position, velocity) in cases().filter(|case| case.0.abs() < 1.0e5) {
        let inertia = coast(position, velocity);
        for t in [0.05, 0.1, 0.2, 0.35, 0.5, 0.8] {
            if inertia.is_settled(t + 0.01) {
                break;
            }
            let rise = inertia.sample(t + 0.01).value - inertia.sample(t - 0.01).value;
            let told = inertia.sample(t).velocity;
            let off = (rise / 0.02 - told).abs();
            assert!(
                off <= 0.01 * told.abs() + 0.5,
                "{position} at {velocity}: {off}"
            );
        }
    }
}

#[test]
fn it_lands_on_the_grid_line_nearest_to_where_it_would_have_stopped() {
    for (position, velocity) in cases() {
        let inertia = coast(position, velocity);
        let free = f64::from(position) + f64::from(velocity) / f64::from(INERTIA_FRICTION);
        let step = (free / f64::from(GRID)).round();
        assert_eq!(inertia.target_step(), step as i64);
        assert_eq!(inertia.target(), (step * f64::from(GRID)) as f32);
        let moved = (f64::from(inertia.target()) - free).abs();
        assert!(
            moved <= f64::from(GRID) / 2.0 + 1e-3,
            "moved the landing by {moved}"
        );
    }
}

#[test]
fn it_lands_exactly_and_stays_there() {
    for (position, velocity) in cases() {
        let inertia = coast(position, velocity);
        let landed = times().find(|&t| inertia.is_settled(t)).unwrap();
        assert!(landed < 3.0, "{position} at {velocity} took {landed} s");
        for t in times().map(|t| landed + t).chain([1.0e9, f64::MAX]) {
            assert!(inertia.is_settled(t), "moving again at {t}");
            let sample = inertia.sample(t);
            assert_eq!((sample.value, sample.velocity), (inertia.target(), 0.0));
        }
    }
}

#[test]
fn landing_is_not_a_visible_snap() {
    for (position, velocity) in cases() {
        let inertia = coast(position, velocity);
        let mut before = inertia.sample(0.0).value;
        for t in times() {
            let now = inertia.sample(t).value;
            // A millisecond at the release speed, plus the settle distance.
            let most = velocity.abs() * 0.001 + 2.0 * SETTLE_DISTANCE + position.abs() * 1e-6;
            assert!(
                (now - before).abs() <= most,
                "jump of {} at {t}",
                now - before
            );
            before = now;
        }
    }
}

#[test]
fn what_is_left_to_travel_only_shrinks() {
    for (position, velocity) in cases() {
        let inertia = coast(position, velocity);
        let mut before = f64::MAX;
        for t in times() {
            let left = inertia.left_at(t);
            assert!(left <= before, "{position} at {velocity}: grows at {t}");
            let away = f64::from(inertia.sample(t).value - inertia.target()).abs();
            let rounding = f64::from(position.abs()) * 1e-6 + 1e-4;
            assert!(
                away <= left + rounding,
                "{away} is more than the bound {left}"
            );
            before = left;
        }
    }
}

#[test]
fn a_throw_only_slows_down() {
    for velocity in [600.0, -600.0, 1500.0, -1500.0, 4000.0, -4000.0] {
        for position in POSITIONS {
            let inertia = coast(position, velocity);
            let mut slowest = velocity.abs();
            for t in times() {
                let speed = inertia.sample(t).velocity.abs();
                // Half a DIP per second allows for the last crawl onto the
                // grid line, which the pull may end from the far side.
                assert!(speed <= slowest + 0.5, "{velocity}: faster at {t}");
                slowest = slowest.min(speed);
            }
        }
    }
}

#[test]
fn the_pull_to_the_grid_never_adds_much_speed() {
    // The pull peaks at the friction rate over e, per DIP it has to cover.
    let most_pull = f64::from(GRID) / 2.0 * f64::from(INERTIA_FRICTION) / std::f64::consts::E;
    for (position, velocity) in cases() {
        let inertia = coast(position, velocity);
        for t in times() {
            let speed = f64::from(inertia.sample(t).velocity).abs();
            assert!(speed <= f64::from(velocity.abs()) + most_pull + 1e-3);
        }
    }
}

#[test]
fn a_fast_throw_never_turns_back() {
    for velocity in [1000.0, -1000.0, 2500.0, -4000.0] {
        for position in POSITIONS {
            let inertia = coast(position, velocity);
            let mut before = inertia.sample(0.0).value;
            for t in times() {
                let now = inertia.sample(t).value;
                let forward = (now - before) * velocity.signum();
                assert!(forward >= -0.1, "{velocity}: back by {forward} at {t}");
                before = now;
            }
        }
    }
}

#[test]
fn a_strip_let_go_at_rest_slides_straight_to_its_line() {
    for position in [3.0, 21.0, 23.0, 40.0, -17.0] {
        let inertia = coast(position, 0.0);
        let target = inertia.target();
        let mut left = (position - target).abs();
        for t in times() {
            let now = (inertia.sample(t).value - target).abs();
            assert!(now <= left, "moves away at {t}");
            left = now;
        }
        assert_eq!(left, 0.0);
    }
}

#[test]
fn the_speed_of_a_throw_is_capped() {
    let wild = coast(10.0, 1.0e7);
    let capped = coast(10.0, INERTIA_MAX_SPEED);
    assert_eq!(wild, capped);
    assert_eq!(coast(10.0, -1.0e7), coast(10.0, -INERTIA_MAX_SPEED));
}

#[test]
fn left_and_right_mirror_each_other() {
    for (position, velocity) in cases() {
        let (right, left) = (coast(position, velocity), coast(-position, -velocity));
        assert_eq!(right.target(), -left.target());
        assert_eq!(right.target_step(), -left.target_step());
        for t in [0.0, 0.016, 0.1, 0.4, 1.0] {
            assert_eq!(right.sample(t).value, -left.sample(t).value);
        }
    }
}

#[test]
fn at_a_reduced_pace_it_is_on_its_line_at_once() {
    for (position, velocity) in cases() {
        let jumped = Inertia::release(2.0, position, velocity, GRID, Pace::Reduced);
        assert_eq!(jumped.target(), coast(position, velocity).target());
        assert!(jumped.is_settled(2.0));
        let sample = jumped.sample(2.0);
        assert_eq!((sample.value, sample.velocity), (jumped.target(), 0.0));
    }
}

#[test]
fn without_a_grid_it_rests_where_it_stops() {
    for grid in [0.0, -44.0, f32::NAN, f32::INFINITY] {
        let inertia = Inertia::release(0.0, 10.0, 500.0, grid, Pace::Full);
        assert_eq!(inertia.target(), 10.0 + 500.0 / INERTIA_FRICTION);
        assert_eq!(inertia.target_step(), 0);
        assert_eq!(inertia.sample(60.0).value, inertia.target());
    }
}

#[test]
fn odd_times_and_broken_numbers_are_harmless() {
    let inertia = coast(10.0, 900.0);
    for t in [-3.0, f64::NEG_INFINITY, f64::NAN] {
        assert_eq!(inertia.sample(t).value, 10.0, "at {t}");
    }
    assert_eq!(inertia.sample(f64::INFINITY).value, inertia.target());

    let broken = coast(f32::NAN, f32::INFINITY);
    assert_eq!(broken, coast(0.0, 0.0));
    for now in [f64::NAN, f64::INFINITY] {
        let stuck = Inertia::release(now, 10.0, 900.0, GRID, Pace::Full);
        assert!(stuck.is_settled(0.0), "coasting on a broken clock");
        assert_eq!(stuck.sample(0.0).value, inertia.target());
    }
}

#[test]
fn the_same_release_gives_the_same_path() {
    let bits = |sample: Sample| (sample.value.to_bits(), sample.velocity.to_bits());
    let (first, second) = (coast(21.9, -900.0), coast(21.9, -900.0));
    let forwards: Vec<_> = times().map(|t| bits(first.sample(t))).collect();
    // Asked from the end back to the start.
    let mut backwards: Vec<_> = times()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|t| bits(second.sample(t)))
        .collect();
    backwards.reverse();
    assert_eq!(forwards, backwards);
}
