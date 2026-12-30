//! The reveal state machine.

use std::marker::PhantomData;

use super::push::Push;
use super::{Effect, Event, Mode, Moment, State, Target, Timer, Zone};
use crate::theme::reveal as tokens;

/// Decides what the panel shows. See the [module documentation](super) for
/// what the host has to do.
#[derive(Clone, Debug)]
pub struct Reveal<P> {
    mode: Mode,
    /// What shows when no full-screen app is in the way.
    shown: Target,
    /// Put away by the user: rests hidden and ignores the edge.
    tucked: bool,
    /// A full-screen app is in front.
    suppressed: bool,
    pointer: Zone,
    /// The pointer carries a file.
    dragging: bool,
    /// The panel has keyboard focus.
    focused: bool,
    /// Cleared by a click at the edge, which is meant for the window below
    /// and not for the notch; set again once the pointer leaves the edge.
    armed: bool,
    /// Shown on request: if the pointer is elsewhere, give it time to arrive
    /// before treating its absence as leaving.
    lingering: bool,
    /// The user closed the panel with the pointer on the notch: resting
    /// there does not open it again before the pointer has left.
    dismissed: bool,
    /// Something wants to be seen on the small notch.
    notice: bool,
    /// A request arrived, so a pending leave timer starts over.
    renew: bool,
    push: Push,
    host: Host,
    page: PhantomData<P>,
}

/// What the host was last told, so effects are sent only for changes.
#[derive(Clone, Copy, Debug)]
struct Host {
    target: Target,
    /// The pending timer and when it is due.
    timer: Option<(Timer, Moment)>,
    raw: bool,
}

impl<P> Reveal<P> {
    /// A machine at rest in `mode`. The host shows [`Reveal::target`] once
    /// and follows [`Effect::Show`] from then on.
    pub fn new(mode: Mode) -> Self {
        let mut reveal = Self {
            mode,
            shown: Target::Hidden,
            tucked: false,
            suppressed: false,
            pointer: Zone::Away,
            dragging: false,
            focused: false,
            armed: true,
            lingering: false,
            dismissed: false,
            notice: false,
            renew: false,
            push: Push::default(),
            host: Host {
                target: Target::Hidden,
                timer: None,
                raw: false,
            },
            page: PhantomData,
        };
        reveal.shown = reveal.floor();
        reveal.host.target = reveal.shown;
        reveal
    }

    /// What the panel shows right now.
    pub fn target(&self) -> Target {
        if self.suppressed {
            Target::Hidden
        } else {
            self.shown
        }
    }

    /// The same, and also why nothing shows when nothing does.
    pub fn state(&self) -> State {
        if self.suppressed {
            return State::Suppressed;
        }
        match self.shown {
            Target::Open => State::Open,
            Target::Small => State::Small,
            Target::Hidden if self.tucked => State::Tucked,
            Target::Hidden => State::Hidden,
        }
    }

    /// Takes one event that happened at `now` and returns what the host has
    /// to do about it, in order.
    #[must_use = "the host has to carry out the effects"]
    pub fn handle(&mut self, now: Moment, event: Event<P>) -> Vec<Effect<P>> {
        let mut out = Vec::new();
        match event {
            Event::Cursor(zone) => self.point(now, zone, self.dragging),
            Event::FileDrag(zone) => self.point(now, zone, true),
            Event::FileDragEnded(zone) => self.point(now, zone, false),
            Event::Click(zone) => {
                self.point(now, zone, self.dragging);
                self.click();
            }
            Event::RawMotion { up } => self.raw_motion(now, up),
            Event::PressDrag { up } => self.press_drag(up),
            Event::Toggle => self.toggle(),
            Event::OpenPage(page) => self.open_page(page, &mut out),
            Event::Open => self.open(),
            Event::Close => self.close(),
            Event::Notice(on) => self.notice = on,
            Event::FullScreen(on) => self.full_screen(now, on),
            Event::Mode(mode) => self.mode = mode,
            Event::Focus(held) => self.focused = held,
            Event::TimerFired(timer) => self.timer_fired(now, timer, &mut out),
        }
        self.settle(now, &mut out);
        out
    }

    fn point(&mut self, now: Moment, zone: Zone, dragging: bool) {
        if zone == Zone::Edge && self.pointer != Zone::Edge {
            self.push.arrive(now);
        }
        if zone != Zone::Edge {
            self.armed = true;
        }
        if !matches!(zone, Zone::Edge | Zone::Notch) {
            self.dismissed = false;
        }
        self.pointer = zone;
        self.dragging = dragging;
    }

    fn click(&mut self) {
        if self.suppressed {
            return;
        }
        match self.shown {
            Target::Small if self.inside() => self.shown = Target::Open,
            Target::Hidden if self.pointer == Zone::Edge => self.armed = false,
            _ => {}
        }
    }

    fn raw_motion(&mut self, now: Moment, up: i32) {
        // The host listens only while the pointer rests on the live edge, so
        // anything outside that is a straggler. Listening never starts
        // without the pointer arriving first, which empties the push.
        if self.host.raw && self.push.add(now, up) {
            self.shown = Target::Small;
        }
    }

    fn press_drag(&mut self, up: f32) {
        if !self.suppressed && self.shown != Target::Hidden && up >= tokens::TUCK_DRAG {
            self.tuck();
        }
    }

    fn toggle(&mut self) {
        if self.suppressed {
            return;
        }
        if self.shown == Target::Hidden {
            self.tucked = false;
            self.shown = Target::Small;
            self.lingering = true;
        } else {
            self.tuck();
        }
    }

    fn tuck(&mut self) {
        self.tucked = true;
        self.shown = Target::Hidden;
    }

    fn open_page(&mut self, page: P, out: &mut Vec<Effect<P>>) {
        if self.suppressed {
            return;
        }
        out.push(Effect::ShowPage(page));
        self.open();
    }

    fn open(&mut self) {
        if self.suppressed {
            return;
        }
        self.shown = Target::Open;
        self.lingering = true;
        self.renew = true;
    }

    fn close(&mut self) {
        if self.suppressed || self.shown != Target::Open {
            return;
        }
        self.shown = Target::Small;
        self.dismissed = self.inside();
    }

    fn full_screen(&mut self, now: Moment, on: bool) {
        if on && !self.suppressed {
            // The host may stop tracking the pointer while nothing can show,
            // so take it to be away until the next report says otherwise.
            self.point(now, Zone::Away, false);
        }
        self.suppressed = on;
    }

    fn timer_fired(&mut self, now: Moment, timer: Timer, out: &mut Vec<Effect<P>>) {
        let Some((pending, due)) = self.host.timer else {
            return;
        };
        if pending != timer {
            return;
        }
        if now < due {
            // Left over from an earlier run of this timer, or fired early.
            // Either way the wait is not over: ask again for the remainder.
            let remaining = u32::try_from(due.since(now)).unwrap_or(u32::MAX);
            out.push(Effect::StartTimer(timer, remaining));
            return;
        }
        self.host.timer = None;
        self.shown = match timer {
            Timer::Dwell | Timer::Close => Target::Small,
            Timer::Rest => Target::Open,
            Timer::Hide => Target::Hidden,
        };
        // Whatever the panel was waiting for, the wait is over.
        self.lingering = false;
    }

    /// The least the panel shows when left alone.
    fn floor(&self) -> Target {
        if (self.notice || self.mode == Mode::AlwaysVisible) && !self.tucked {
            Target::Small
        } else {
            Target::Hidden
        }
    }

    /// Whether the pointer is on what the panel shows.
    fn inside(&self) -> bool {
        match self.shown {
            Target::Hidden => false,
            Target::Small => matches!(self.pointer, Zone::Edge | Zone::Notch),
            Target::Open => self.pointer != Zone::Away,
        }
    }

    /// Whether the pointer resting on the small notch opens it. Something
    /// that is dragged there always does.
    fn opens_by_resting(&self) -> bool {
        self.inside() && (self.dragging || !(self.notice || self.dismissed))
    }

    /// Whether the pointer rests on the edge and that may reveal the notch.
    fn on_live_edge(&self) -> bool {
        !self.suppressed
            && !self.tucked
            && self.shown == Target::Hidden
            && self.pointer == Zone::Edge
            && self.armed
    }

    /// The timer the current situation calls for, with its full duration.
    fn wanted_timer(&self) -> Option<(Timer, u32)> {
        if self.suppressed {
            return None;
        }
        let pick = |plain, dragging| if self.dragging { dragging } else { plain };
        let leave = |plain| {
            if self.lingering {
                tokens::LINGER_MS
            } else {
                plain
            }
        };
        match self.shown {
            Target::Hidden if self.on_live_edge() => {
                Some((Timer::Dwell, pick(tokens::DWELL_MS, tokens::DRAG_DWELL_MS)))
            }
            Target::Hidden => None,
            Target::Small if self.opens_by_resting() => {
                Some((Timer::Rest, pick(tokens::REST_MS, tokens::DRAG_REST_MS)))
            }
            Target::Small if self.inside() => None,
            Target::Small if self.focused || self.floor() == Target::Small => None,
            Target::Small => Some((Timer::Hide, leave(tokens::HIDE_MS))),
            Target::Open if self.inside() || self.focused => None,
            Target::Open => Some((Timer::Close, leave(tokens::CLOSE_MS))),
        }
    }

    /// Brings the host in line with the current situation: the target, the
    /// one timer that should be pending, and raw input.
    fn settle(&mut self, now: Moment, out: &mut Vec<Effect<P>>) {
        self.shown = self.shown.max(self.floor());
        let target = self.target();
        if target != self.host.target {
            self.host.target = target;
            out.push(Effect::Show(target));
        }
        self.settle_timer(now, out);
        let raw = self.on_live_edge();
        if raw != self.host.raw {
            self.host.raw = raw;
            out.push(Effect::ListenRaw(raw));
        }
    }

    fn settle_timer(&mut self, now: Moment, out: &mut Vec<Effect<P>>) {
        let wanted = self.wanted_timer();
        let renew = std::mem::take(&mut self.renew);
        if !matches!(wanted, Some((Timer::Close | Timer::Hide, _))) {
            // The pointer or the keyboard is on the panel, or nothing shows.
            self.lingering = false;
        }
        if let Some((pending, due)) = self.host.timer {
            let same = wanted.filter(|&(timer, _)| timer == pending);
            match same {
                // A running timer keeps its deadline unless the wait became
                // shorter, as when a file drag joins a dwell.
                Some((_, ms)) if !renew && due <= now.after(ms) => return,
                // Starting it again replaces it; no need to cancel first.
                Some(_) => {}
                None => out.push(Effect::CancelTimer(pending)),
            }
            self.host.timer = None;
        }
        if let Some((timer, ms)) = wanted {
            self.host.timer = Some((timer, now.after(ms)));
            out.push(Effect::StartTimer(timer, ms));
        }
    }
}
