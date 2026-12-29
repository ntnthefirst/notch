//! The spring formulas against textbook closed forms, against a brute-force
//! simulation, and against the laws a damped spring obeys.

use super::*;

/// One unit short of the target and standing still: a step response.
const STEP: Displacement = Displacement {
    offset: -1.0,
    velocity: 0.0,
};

/// Springs on both sides of critical damping, and right next to it.
const SPRINGS: [(f32, f32); 9] = [
    (0.42, 0.8),
    (0.3, 1.0),
    (0.18, 1.0),
    (0.5, 0.3),
    (0.4, 2.5),
    (0.25, 0.999),
    (0.25, 1.001),
    (0.25, 0.999_999_94),
    (0.25, 1.000_000_1),
];

const STARTS: [(f64, f64); 6] = [
    (-1.0, 0.0),
    (1.0, 5.0),
    (-120.0, 900.0),
    (0.0, -3.0),
    (40.0, -2000.0),
    (176.0, 0.0),
];

fn start(offset: f64, velocity: f64) -> Displacement {
    Displacement { offset, velocity }
}

/// The first two seconds, a millisecond apart.
fn times() -> impl Iterator<Item = f64> {
    (0..=2000).map(|ms| f64::from(ms) / 1000.0)
}

fn assert_close(got: f64, wanted: f64, tolerance: f64, what: &str) {
    assert!(
        (got - wanted).abs() <= tolerance,
        "{what}: got {got}, wanted {wanted}"
    );
}

/// The same spring worked out the slow way: the equation of motion
/// `a = -2 zeta omega v - omega^2 x`, stepped with fourth-order Runge-Kutta.
fn simulate(omega: f64, zeta: f64, from: Displacement, seconds: f64) -> Displacement {
    let pull = |x: f64, v: f64| -2.0 * zeta * omega * v - omega * omega * x;
    let steps = (seconds / 1.0e-5).round() as u32;
    let dt = seconds / f64::from(steps);
    let (mut x, mut v) = (from.offset, from.velocity);
    for _ in 0..steps {
        let (k1x, k1v) = (v, pull(x, v));
        let (k2x, k2v) = (
            v + k1v * dt / 2.0,
            pull(x + k1x * dt / 2.0, v + k1v * dt / 2.0),
        );
        let (k3x, k3v) = (
            v + k2v * dt / 2.0,
            pull(x + k2x * dt / 2.0, v + k2v * dt / 2.0),
        );
        let (k4x, k4v) = (v + k3v * dt, pull(x + k3x * dt, v + k3v * dt));
        x += (k1x + 2.0 * k2x + 2.0 * k3x + k4x) * dt / 6.0;
        v += (k1v + 2.0 * k2v + 2.0 * k3v + k4v) * dt / 6.0;
    }
    start(x, v)
}

#[test]
fn critical_damping_matches_its_closed_form() {
    let spring = Spring::new(0.3, 1.0);
    let w = TAU / f64::from(0.3_f32);
    for t in times() {
        let got = spring.after(STEP, t);
        let decay = (-w * t).exp();
        assert_close(got.offset, -(1.0 + w * t) * decay, 1e-12, "offset");
        assert_close(got.velocity, w * w * t * decay, 1e-10, "velocity");
    }
}

#[test]
fn light_damping_matches_the_textbook_step_response() {
    let spring = Spring::new(0.42, 0.8);
    let w = TAU / f64::from(0.42_f32);
    let z = f64::from(0.8_f32);
    let root = (1.0 - z * z).sqrt();
    for t in times() {
        let got = spring.after(STEP, t);
        let decay = (-z * w * t).exp();
        let (sin, cos) = (w * root * t).sin_cos();
        assert_close(got.offset, -decay * (cos + z / root * sin), 1e-12, "offset");
        assert_close(got.velocity, w / root * decay * sin, 1e-10, "velocity");
    }
}

#[test]
fn heavy_damping_matches_the_textbook_step_response() {
    let spring = Spring::new(0.4, 2.5);
    let w = TAU / f64::from(0.4_f32);
    let root = (2.5_f64 * 2.5 - 1.0).sqrt();
    let (slow, fast) = (w * (2.5 - root), w * (2.5 + root));
    for t in times() {
        let got = spring.after(STEP, t);
        let (a, b) = ((-slow * t).exp(), (-fast * t).exp());
        let offset = (slow * b - fast * a) / (fast - slow);
        let velocity = slow * fast * (a - b) / (fast - slow);
        assert_close(got.offset, offset, 1e-12, "offset");
        assert_close(got.velocity, velocity, 1e-10, "velocity");
    }
}

#[test]
fn every_kind_of_spring_agrees_with_a_simulation() {
    for (response, damping) in SPRINGS {
        let spring = Spring::new(response, damping);
        let (omega, zeta) = (TAU / f64::from(response), f64::from(damping));
        for (offset, velocity) in STARTS {
            let from = start(offset, velocity);
            let scale = offset.abs() + velocity.abs() / omega;
            for seconds in [0.02, 0.15, 0.6] {
                let got = spring.after(from, seconds);
                let wanted = simulate(omega, zeta, from, seconds);
                let what = format!("{spring:?} from {from:?} after {seconds} s");
                assert_close(got.offset, wanted.offset, 1e-6 * scale, &what);
                assert_close(got.velocity, wanted.velocity, 1e-6 * scale * omega, &what);
            }
        }
    }
}

#[test]
fn the_start_is_returned_at_time_zero() {
    for (response, damping) in SPRINGS {
        for (offset, velocity) in STARTS {
            let got = Spring::new(response, damping).after(start(offset, velocity), 0.0);
            assert_close(got.offset, offset, 1e-12 * (1.0 + offset.abs()), "offset");
            assert_close(
                got.velocity,
                velocity,
                1e-9 * (1.0 + velocity.abs()),
                "velocity",
            );
        }
    }
}

#[test]
fn stopping_and_going_on_gives_the_same_path() {
    for (response, damping) in SPRINGS {
        let spring = Spring::new(response, damping);
        let omega = spring.frequency();
        for (offset, velocity) in STARTS {
            let from = start(offset, velocity);
            let scale = offset.abs() + velocity.abs() / omega;
            let whole = spring.after(from, 0.31);
            let halfway = spring.after(from, 0.1);
            let resumed = spring.after(halfway, 0.21);
            assert_close(resumed.offset, whole.offset, 1e-9 * scale, "offset");
            assert_close(
                resumed.velocity,
                whole.velocity,
                1e-9 * scale * omega,
                "velocity",
            );
        }
    }
}

#[test]
fn energy_never_grows() {
    for (response, damping) in SPRINGS {
        let spring = Spring::new(response, damping);
        for (offset, velocity) in STARTS {
            let from = start(offset, velocity);
            let mut before = spring.reach(from);
            for t in times() {
                let now = spring.reach(spring.after(from, t));
                let slack = 1e-9 * spring.reach(from);
                assert!(now <= before + slack, "{spring:?} from {from:?} at {t}");
                before = now;
            }
            assert!(
                before < 0.01 * spring.reach(from),
                "{spring:?} keeps ringing"
            );
        }
    }
}

#[test]
fn the_reach_bounds_every_later_offset() {
    let spring = Spring::new(0.5, 0.3);
    let from = start(40.0, -2000.0);
    for early in [0.0, 0.05, 0.3] {
        let bound = spring.reach(spring.after(from, early));
        let furthest = times()
            .map(|t| spring.after(from, early + t).offset.abs())
            .fold(0.0, f64::max);
        assert!(furthest <= bound * (1.0 + 1e-9), "{furthest} past {bound}");
    }
}

#[test]
fn tiny_and_huge_times_stay_finite_and_end_at_rest() {
    for (response, damping) in SPRINGS {
        let spring = Spring::new(response, damping);
        for from in [start(1.0, 0.0), start(-1.0e12, 3.0e9), start(0.0, 0.0)] {
            for t in [0.0, 1.0e-300, 1.0e-12, 1.0e-3, 1.0e3, 1.0e9] {
                let got = spring.after(from, t);
                assert!(got.offset.is_finite() && got.velocity.is_finite());
            }
            assert_eq!(spring.after(from, 1.0e9), start(0.0, 0.0));
            let barely = spring.after(from, 1.0e-12);
            assert_close(
                barely.offset,
                from.offset,
                1e-6 * (1.0 + from.offset.abs()),
                "tiny",
            );
        }
    }
}

#[test]
fn careless_presets_still_come_to_rest() {
    let careless = [
        (0.0, 0.0),
        (-3.0, -3.0),
        (f32::NAN, f32::NAN),
        (f32::INFINITY, f32::INFINITY),
        (1.0e-30, 1.0e30),
    ];
    for (response, damping) in careless {
        let spring = Spring::new(response, damping);
        for t in [0.0, 1.0e-6, 0.016, 1.0, 1.0e4] {
            let got = spring.after(start(100.0, -50.0), t);
            assert!(got.offset.is_finite() && got.velocity.is_finite());
            assert!(spring.reach(got).is_finite());
        }
        assert_eq!(spring.reach(spring.after(start(100.0, -50.0), 1.0e9)), 0.0);
    }
}
