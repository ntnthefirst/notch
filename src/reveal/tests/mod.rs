//! Scenario tests. Each test is a table: at this time this happens, and
//! these are the effects and the state expected right after it.

use super::*;
use crate::theme::reveal as tokens;

mod always;
mod edge;
mod files;
mod full_screen;
mod notice;
mod open;
mod pages;
mod small;
mod soak;
mod tuck;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Clipboard,
    Notes,
}

type Fx = Effect<Page>;

/// Time in milliseconds, what happens, the expected effects, the expected
/// state afterwards.
type Step = (u64, Event<Page>, Vec<Fx>, State);

/// Plays a scenario in auto-hide mode.
fn auto(steps: Vec<Step>) {
    play(Mode::AutoHide, steps);
}

/// Plays a scenario in always-visible mode.
fn always(steps: Vec<Step>) {
    play(Mode::AlwaysVisible, steps);
}

fn play(mode: Mode, steps: Vec<Step>) {
    let mut reveal = Reveal::new(mode);
    for (index, (at, event, effects, state)) in steps.into_iter().enumerate() {
        let got = reveal.handle(Moment(at), event);
        assert_eq!(got, effects, "effects of step {index}, {event:?}");
        assert_eq!(reveal.state(), state, "state after step {index}, {event:?}");
    }
}

const DWELL: u64 = tokens::DWELL_MS as u64;
const DRAG_DWELL: u64 = tokens::DRAG_DWELL_MS as u64;
const REST: u64 = tokens::REST_MS as u64;
const DRAG_REST: u64 = tokens::DRAG_REST_MS as u64;
const CLOSE: u64 = tokens::CLOSE_MS as u64;
const HIDE: u64 = tokens::HIDE_MS as u64;
const LINGER: u64 = tokens::LINGER_MS as u64;
const SETTLE: u64 = tokens::PUSH_SETTLE_MS as u64;

/// A raw movement that is a push all by itself.
const SHOVE: i32 = tokens::PUSH_THRESHOLD as i32;
/// A raw movement of which two in quick succession make a push.
const NUDGE: i32 = SHOVE * 3 / 5;

/// When [`to_small`] ends.
const SMALL_AT: u64 = DWELL;
/// When [`to_open`] ends.
const OPEN_AT: u64 = DWELL + REST;

/// Rests on the edge until the small notch shows. The pointer stays put.
fn to_small() -> Vec<Step> {
    vec![
        (0, cursor(Zone::Edge), armed(), State::Hidden),
        (SMALL_AT, fired(Timer::Dwell), revealed(REST), State::Small),
    ]
}

/// Keeps resting until the panel is open. The pointer stays put.
fn to_open() -> Vec<Step> {
    let mut steps = to_small();
    steps.push((
        OPEN_AT,
        fired(Timer::Rest),
        vec![show(Target::Open)],
        State::Open,
    ));
    steps
}

/// `first` followed by `rest`.
fn then(mut first: Vec<Step>, rest: Vec<Step>) -> Vec<Step> {
    first.extend(rest);
    first
}

/// The effects of the pointer reaching the edge of a hidden panel.
fn armed() -> Vec<Fx> {
    vec![start(Timer::Dwell, DWELL), raw(true)]
}

/// The effects of the pointer leaving that edge again.
fn disarmed() -> Vec<Fx> {
    vec![cancel(Timer::Dwell), raw(false)]
}

/// The effects of the dwell running out, with `rest` ms until it opens.
fn revealed(rest: u64) -> Vec<Fx> {
    vec![show(Target::Small), start(Timer::Rest, rest), raw(false)]
}

/// The effects of a push completing while the dwell is still pending.
fn pushed(rest: u64) -> Vec<Fx> {
    vec![
        show(Target::Small),
        cancel(Timer::Dwell),
        start(Timer::Rest, rest),
        raw(false),
    ]
}

/// The effects of the close delay running out with the pointer elsewhere.
fn closed() -> Vec<Fx> {
    vec![show(Target::Small), start(Timer::Hide, HIDE)]
}

fn cursor(zone: Zone) -> Event<Page> {
    Event::Cursor(zone)
}

fn push(up: i32) -> Event<Page> {
    Event::RawMotion { up }
}

fn fired(timer: Timer) -> Event<Page> {
    Event::TimerFired(timer)
}

fn show(target: Target) -> Fx {
    Effect::Show(target)
}

fn start(timer: Timer, ms: u64) -> Fx {
    Effect::StartTimer(timer, u32::try_from(ms).unwrap())
}

fn cancel(timer: Timer) -> Fx {
    Effect::CancelTimer(timer)
}

fn raw(on: bool) -> Fx {
    Effect::ListenRaw(on)
}

#[test]
fn a_new_machine_rests_at_the_floor_of_its_mode() {
    let hidden = Reveal::<Page>::new(Mode::AutoHide);
    assert_eq!(hidden.target(), Target::Hidden);
    assert_eq!(hidden.state(), State::Hidden);

    let small = Reveal::<Page>::new(Mode::AlwaysVisible);
    assert_eq!(small.target(), Target::Small);
    assert_eq!(small.state(), State::Small);
}

#[test]
fn moments_do_not_wrap() {
    assert_eq!(Moment(5).after(10), Moment(15));
    assert_eq!(Moment(u64::MAX).after(10), Moment(u64::MAX));
    assert_eq!(Moment(15).since(Moment(5)), 10);
    assert_eq!(Moment(5).since(Moment(15)), 0);
}
