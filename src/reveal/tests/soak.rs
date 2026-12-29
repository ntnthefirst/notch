//! Long pseudo-random runs against a model of the host. Whatever order
//! things happen in, the effects must stay consistent and the panel must
//! never get stuck.

use super::*;

const ZONES: [Zone; 4] = [Zone::Edge, Zone::Notch, Zone::Panel, Zone::Away];
const TIMERS: [Timer; 4] = [Timer::Dwell, Timer::Rest, Timer::Close, Timer::Hide];

/// A small fixed-seed generator, so every run is the same.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len() as u64) as usize]
    }
}

/// What a correct host would hold after carrying out every effect.
struct Host {
    target: Target,
    /// The pending timer and when it is due.
    timer: Option<(Timer, u64)>,
    raw: bool,
}

impl Host {
    /// Carries out one batch, checking that no effect is pointless or wrong.
    fn carry_out(&mut self, now: u64, effects: &[Fx], context: &str) {
        for effect in effects {
            match *effect {
                Effect::Show(target) => {
                    assert_ne!(target, self.target, "{context}: shown twice");
                    self.target = target;
                }
                Effect::ShowPage(_) => {}
                Effect::CancelTimer(timer) => {
                    let pending = self.timer.take().map(|(pending, _)| pending);
                    assert_eq!(
                        pending,
                        Some(timer),
                        "{context}: cancelled a timer not pending"
                    );
                }
                Effect::StartTimer(timer, ms) => {
                    assert!(ms > 0, "{context}: a timer of no duration");
                    if let Some((pending, _)) = self.timer {
                        assert_eq!(pending, timer, "{context}: two timers pending");
                    }
                    self.timer = Some((timer, now + u64::from(ms)));
                }
                Effect::ListenRaw(on) => {
                    assert_ne!(on, self.raw, "{context}: raw input switched twice");
                    self.raw = on;
                }
            }
        }
        if effects.iter().any(|e| matches!(e, Effect::ShowPage(_))) {
            assert_eq!(
                self.target,
                Target::Open,
                "{context}: a page without a panel"
            );
        }
    }
}

struct Run {
    reveal: Reveal<Page>,
    host: Host,
    now: u64,
    mode: Mode,
    pointer: Zone,
    log: Vec<(u64, Vec<Fx>)>,
}

impl Run {
    fn new(mode: Mode) -> Self {
        let reveal = Reveal::new(mode);
        let host = Host {
            target: reveal.target(),
            timer: None,
            raw: false,
        };
        Self {
            reveal,
            host,
            now: 0,
            mode,
            pointer: Zone::Away,
            log: Vec::new(),
        }
    }

    fn feed(&mut self, event: Event<Page>) {
        match event {
            Event::Cursor(zone)
            | Event::Click(zone)
            | Event::FileDrag(zone)
            | Event::FileDragEnded(zone) => self.pointer = zone,
            Event::FullScreen(true) if self.reveal.state() != State::Suppressed => {
                self.pointer = Zone::Away;
            }
            Event::Mode(mode) => self.mode = mode,
            // A one-shot timer that has run out is spent, whichever message
            // reports it.
            Event::TimerFired(timer) if self.host.timer.is_some_and(|it| it.0 == timer) => {
                self.host.timer = self.host.timer.filter(|&(_, due)| due > self.now);
            }
            _ => {}
        }
        let context = format!("{event:?} at {}", self.now);
        let effects = self.reveal.handle(Moment(self.now), event);
        self.host.carry_out(self.now, &effects, &context);
        self.check(&context);
        self.log.push((self.now, effects));
    }

    /// What must hold after every single event.
    fn check(&self, context: &str) {
        let state = self.reveal.state();
        assert_eq!(self.host.target, self.reveal.target(), "{context}: target");
        if self.host.raw {
            assert_eq!(state, State::Hidden, "{context}: listening while {state:?}");
            assert_eq!(
                self.pointer,
                Zone::Edge,
                "{context}: listening off the edge"
            );
        }
        if matches!(state, State::Suppressed | State::Tucked) {
            assert_eq!(
                self.host.target,
                Target::Hidden,
                "{context}: shows while {state:?}"
            );
            assert!(
                self.host.timer.is_none(),
                "{context}: timer while {state:?}"
            );
        }
        if self.mode == Mode::AlwaysVisible {
            assert_ne!(state, State::Hidden, "{context}: below small");
        }
        match self.host.timer.map(|(timer, _)| timer) {
            Some(Timer::Dwell) => assert_eq!(state, State::Hidden, "{context}: dwell"),
            Some(Timer::Rest | Timer::Hide) => assert_eq!(state, State::Small, "{context}"),
            Some(Timer::Close) => assert_eq!(state, State::Open, "{context}: close"),
            None => {}
        }
    }

    /// Lets the pending timer run out, the way a host timer would.
    fn fire_pending(&mut self) -> bool {
        let Some((timer, due)) = self.host.timer else {
            return false;
        };
        self.now = self.now.max(due);
        self.feed(Event::TimerFired(timer));
        true
    }

    fn random_event(&mut self, dice: &mut Dice) {
        self.now += dice.roll(400);
        let event = match dice.roll(40) {
            0..=11 => Event::Cursor(dice.pick(&ZONES)),
            12..=17 => Event::RawMotion {
                up: dice.roll(160) as i32 - 40,
            },
            18..=20 => Event::Click(dice.pick(&ZONES)),
            21..=22 => Event::FileDrag(dice.pick(&ZONES)),
            23 => Event::FileDragEnded(dice.pick(&ZONES)),
            24 => Event::PressDrag {
                up: dice.roll(60) as f32 - 10.0,
            },
            25 => Event::Toggle,
            26 => Event::OpenPage(dice.pick(&[Page::Clipboard, Page::Notes])),
            27 => Event::FullScreen(dice.roll(3) == 0),
            28 => Event::Mode(dice.pick(&[Mode::AutoHide, Mode::AlwaysVisible])),
            29..=30 => Event::Focus(dice.roll(2) == 0),
            // A timer message that may be stray, early or late.
            31..=33 => Event::TimerFired(dice.pick(&TIMERS)),
            _ => {
                self.fire_pending();
                return;
            }
        };
        self.feed(event);
    }

    /// Takes the pointer and the keyboard away and lets the timers run out.
    fn come_to_rest(&mut self) {
        self.feed(Event::FullScreen(false));
        self.feed(Event::Focus(false));
        self.feed(Event::Cursor(Zone::Away));
        let mut fired = 0;
        while self.fire_pending() {
            fired += 1;
            assert!(fired <= 4, "timers keep each other going");
        }
    }
}

fn run(seed: u64, mode: Mode, events: usize) -> Run {
    let mut dice = Dice(seed);
    let mut run = Run::new(mode);
    for _ in 0..events {
        run.random_event(&mut dice);
    }
    run
}

#[test]
fn effects_stay_consistent_whatever_happens() {
    for seed in 0..200 {
        let mode = if seed % 2 == 0 {
            Mode::AutoHide
        } else {
            Mode::AlwaysVisible
        };
        run(seed, mode, 2000);
    }
}

#[test]
fn left_alone_the_panel_always_comes_to_rest() {
    for seed in 0..200 {
        let mut run = run(seed, Mode::AutoHide, 300 + seed as usize);
        run.come_to_rest();
        let state = run.reveal.state();
        let rest = match run.mode {
            Mode::AutoHide => matches!(state, State::Hidden | State::Tucked),
            Mode::AlwaysVisible => matches!(state, State::Small | State::Tucked),
        };
        assert!(rest, "seed {seed}: left alone in {state:?}");
        assert!(run.host.timer.is_none(), "seed {seed}: a timer is left");
        assert!(!run.host.raw, "seed {seed}: still listening");
    }
}

#[test]
fn the_same_events_give_the_same_effects() {
    let first = run(7, Mode::AutoHide, 3000);
    let second = run(7, Mode::AutoHide, 3000);
    assert_eq!(first.log, second.log);
    assert!(first.log.iter().any(|(_, effects)| !effects.is_empty()));
}

#[test]
fn every_state_and_every_timer_is_reached() {
    let mut states = Vec::new();
    let mut timers = Vec::new();
    for seed in 0..50 {
        let mut dice = Dice(seed);
        let mut run = Run::new(Mode::AutoHide);
        for _ in 0..2000 {
            run.random_event(&mut dice);
            let state = run.reveal.state();
            if !states.contains(&state) {
                states.push(state);
            }
            let timer = run.host.timer.map(|(timer, _)| timer);
            if !timers.contains(&timer) {
                timers.push(timer);
            }
        }
    }
    assert_eq!(states.len(), 5, "reached only {states:?}");
    // Each of the four timers, and none at all.
    assert_eq!(timers.len(), 5, "started only {timers:?}");
}
