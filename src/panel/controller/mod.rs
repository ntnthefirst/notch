//! The panel without its window. Everything that happens comes in as a
//! call, and what has to be done about it goes out as a list of
//! [`Command`]s for the window to carry out. Nothing here calls Windows, so
//! every rule can be tested with a made-up desktop and a made-up clock.

mod command;
mod output;
#[cfg(test)]
mod tests;

pub use command::{Command, TimerId};

use super::clock::Tick;
use super::desk::Desk;
use super::gesture::{Gesture, Gestures};
use super::hit;
use super::intents::{MediaIntent, PageIntent};
use super::morph::Morph;
use super::placement::Placement;
use super::watch::Watcher;
use crate::geometry::Rect;
use crate::motion::Pace;
use crate::platform::message::{Axis, PointerEvent};
use crate::platform::px::PxPoint;
use crate::platform::rawinput::RawMouse;
use crate::reveal::{Effect, Event, Mode, Moment, Reveal, State, Target, Timer, Zone};
use crate::settings::pages::Page;

/// The state of the panel and the rules that move it.
pub struct Controller {
    reveal: Reveal<Page>,
    morph: Morph,
    gestures: Gestures,
    watcher: Watcher,
    placement: Option<Placement>,
    pace: Pace,
    zone: Zone,
    /// The reveal rules want the reports of the mouse.
    listening: bool,
    // What the window was last told, so it is only told of changes.
    raw: bool,
    polling: bool,
    animating: bool,
    visible: bool,
    capturing: bool,
    /// A button of the mouse is down that was down before the pointer came
    /// to the edge: whatever it holds is being carried there.
    carried: bool,
    /// A file or a piece of text is dragged over the window.
    dragging: bool,
    /// The strip of the window that is kept solid for a drag to land on.
    catch: Option<Rect>,
}

impl Controller {
    /// A panel that shows nothing yet. Call [`Controller::start`] next.
    pub fn new(mode: Mode) -> Self {
        Self {
            reveal: Reveal::new(mode),
            morph: Morph::new(Target::Hidden),
            gestures: Gestures::default(),
            watcher: Watcher::default(),
            placement: None,
            pace: Pace::Full,
            zone: Zone::Away,
            listening: false,
            raw: false,
            polling: false,
            animating: false,
            visible: false,
            capturing: false,
            carried: false,
            dragging: false,
            catch: None,
        }
    }

    /// Reads the desktop and shows what the mode asks for.
    pub fn start(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        let mut out = Vec::new();
        self.read(desk);
        let target = self.reveal.target();
        if target != Target::Hidden {
            self.show(now, target, &mut out);
        }
        self.sync(now, desk, &mut out);
        out
    }

    /// A monitor, the scaling, the work area or a setting of Windows
    /// changed: work out again where the panel goes, and draw it there.
    pub fn surroundings(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        let mut out = Vec::new();
        let before = self.placement;
        self.read(desk);
        if self.placement != before {
            self.step(now, &mut out);
            self.look_at(now, desk, &mut out);
        }
        self.sync(now, desk, &mut out);
        out
    }

    /// The timer that reads the cursor is due.
    pub fn look(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        let mut out = Vec::new();
        // A timer that was stopped can still have one message under way.
        if self.polling {
            self.look_at(now, desk, &mut out);
            self.sync(now, desk, &mut out);
        }
        out
    }

    /// The timer for the next frame is due.
    pub fn frame(&mut self, now: Tick) -> Vec<Command> {
        let mut out = Vec::new();
        if self.animating {
            self.step(now, &mut out);
        }
        out
    }

    /// A wait of the reveal rules is over.
    pub fn timer(&mut self, now: Tick, desk: &dyn Desk, timer: Timer) -> Vec<Command> {
        self.event(now, desk, Event::TimerFired(timer))
    }

    /// The mouse reported something.
    pub fn raw_mouse(&mut self, now: Tick, desk: &dyn Desk, report: RawMouse) -> Vec<Command> {
        let mut out = Vec::new();
        if self.watcher.stirred(now.millis()) {
            self.look_at(now, desk, &mut out);
        }
        if self.listening {
            if report.primary_pressed && self.reveal.target() == Target::Hidden {
                // The panel is not there to be clicked: this click is for
                // whatever lies under the edge.
                self.feed(now, Event::Click(Zone::Edge), &mut out);
            } else if report.dy != 0 {
                let up = report.dy.saturating_neg();
                self.feed(now, Event::RawMotion { up }, &mut out);
            }
        }
        self.sync(now, desk, &mut out);
        out
    }

    /// The pointer did something over the window, at this pixel of it.
    pub fn pointer(
        &mut self,
        now: Tick,
        desk: &dyn Desk,
        event: PointerEvent,
        at: PxPoint,
    ) -> Vec<Command> {
        let mut out = Vec::new();
        let Some(placement) = self.placement else {
            return out;
        };
        self.watcher.stirred(now.millis());
        let origin = placement.window.origin();
        let on_desktop = PxPoint::new(origin.x.saturating_add(at.x), origin.y.saturating_add(at.y));
        self.point(now, placement.zone(on_desktop), &mut out);
        let spot = placement.to_stage(at);
        match event {
            PointerEvent::Moved => {
                if let Some(Gesture::Drag { up }) = self.gestures.moved(spot) {
                    self.feed(now, Event::PressDrag { up }, &mut out);
                }
            }
            PointerEvent::Pressed(button) => {
                let shell = self.morph.shape(now.seconds(), placement.centre());
                if hit::on_shell(&shell, spot) {
                    self.gestures.pressed(button, spot);
                }
            }
            PointerEvent::Released(button) => match self.gestures.released(button, spot) {
                Some(Gesture::Click) => self.feed(now, Event::Click(self.zone), &mut out),
                Some(Gesture::MiddleClick) if self.reveal.target() == Target::Small => {
                    out.push(Command::Media(MediaIntent::ToggleMute));
                }
                _ => {}
            },
        }
        let holding = self.gestures.holding();
        if holding != self.capturing {
            self.capturing = holding;
            out.push(Command::Capture(holding));
        }
        self.sync(now, desk, &mut out);
        out
    }

    /// A wheel turned or fingers slid over the shell. On the small notch
    /// that is for the music, on the open panel for the pages.
    pub fn wheel(&mut self, now: Tick, axis: Axis, delta: i32) -> Vec<Command> {
        let Some(gesture) = self.gestures.wheel(axis, delta, now.millis()) else {
            return Vec::new();
        };
        Command::for_wheel(self.reveal.target(), gesture)
            .into_iter()
            .collect()
    }

    /// Windows took the pointer away while a button was down.
    pub fn capture_lost(&mut self) {
        self.gestures.cancelled();
        self.capturing = false;
    }

    /// The hotkey that hides the panel and brings it back.
    pub fn toggle(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        self.event(now, desk, Event::Toggle)
    }

    /// Something asks for the panel to open on this page.
    pub fn open_page(&mut self, now: Tick, desk: &dyn Desk, page: Page) -> Vec<Command> {
        self.event(now, desk, Event::OpenPage(page))
    }

    /// A full-screen app came to the front, or went away.
    pub fn full_screen(&mut self, now: Tick, desk: &dyn Desk, on: bool) -> Vec<Command> {
        self.event(now, desk, Event::FullScreen(on))
    }

    /// The user chose another mode.
    pub fn set_mode(&mut self, now: Tick, desk: &dyn Desk, mode: Mode) -> Vec<Command> {
        self.event(now, desk, Event::Mode(mode))
    }

    /// The window got the keyboard, or lost it.
    pub fn focus(&mut self, now: Tick, desk: &dyn Desk, held: bool) -> Vec<Command> {
        self.event(now, desk, Event::Focus(held))
    }

    /// A file or a piece of text is dragged over the window, with the
    /// pointer at this pixel of the desktop.
    pub fn drag_over(&mut self, now: Tick, desk: &dyn Desk, at: PxPoint) -> Vec<Command> {
        let mut out = Vec::new();
        let zone = self.zone_of(Some(at));
        // Windows repeats this for as long as the drag rests on the window.
        if !self.dragging || zone != self.zone {
            self.dragging = true;
            self.zone = zone;
            self.feed(now, Event::FileDrag(zone), &mut out);
        }
        self.sync(now, desk, &mut out);
        out
    }

    /// That drag is over: dropped, called off, or gone elsewhere.
    pub fn drag_ended(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        let mut out = Vec::new();
        if self.dragging {
            self.dragging = false;
            self.zone = self.zone_of(desk.cursor());
            self.feed(now, Event::FileDragEnded(self.zone), &mut out);
        }
        self.sync(now, desk, &mut out);
        out
    }

    /// Someone started the app again: show the notch when nothing shows.
    pub fn reveal(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        if self.reveal.target() == Target::Hidden {
            self.event(now, desk, Event::Toggle)
        } else {
            Vec::new()
        }
    }

    /// Whether this pixel of the desktop is on the shell as it is drawn,
    /// or on the strip that waits for a drag.
    pub fn on_shell(&self, now: Tick, pixel: PxPoint) -> bool {
        let Some(placement) = self.placement.filter(|_| self.visible) else {
            return false;
        };
        if self.catch.is_some() && placement.edge.contains(pixel) {
            return true;
        }
        let shell = self.morph.shape(now.seconds(), placement.centre());
        hit::on_shell(&shell, placement.to_stage(placement.to_window(pixel)))
    }

    /// What shows, and why nothing shows when nothing does.
    pub fn state(&self) -> State {
        self.reveal.state()
    }

    /// Whether the shell is still on its way to its shape.
    pub fn is_animating(&self) -> bool {
        self.animating
    }

    /// Where the panel is on the desktop, when there is a monitor for it.
    pub fn placement(&self) -> Option<Placement> {
        self.placement
    }

    fn event(&mut self, now: Tick, desk: &dyn Desk, event: Event<Page>) -> Vec<Command> {
        let mut out = Vec::new();
        self.feed(now, event, &mut out);
        self.sync(now, desk, &mut out);
        out
    }

    fn read(&mut self, desk: &dyn Desk) {
        self.placement = desk.monitor().map(|monitor| Placement::on(&monitor));
        self.pace = Pace::from_reduced(!desk.animations());
    }

    /// Reads the cursor and passes on where it is.
    fn look_at(&mut self, now: Tick, desk: &dyn Desk, out: &mut Vec<Command>) {
        let cursor = desk.cursor();
        self.watcher.looked(cursor, now.millis());
        let zone = self.zone_of(cursor);
        // A button pressed on the edge itself is a click for whatever lies
        // under it. Only one that was down on the way there carries
        // something.
        self.carried = desk.primary_down() && (zone != Zone::Edge || self.carried);
        self.point(now, zone, out);
    }

    fn zone_of(&self, cursor: Option<PxPoint>) -> Zone {
        match (self.placement, cursor) {
            (Some(placement), Some(cursor)) => placement.zone(cursor),
            _ => Zone::Away,
        }
    }

    fn point(&mut self, now: Tick, zone: Zone, out: &mut Vec<Command>) {
        if zone != self.zone {
            self.zone = zone;
            self.feed(now, Event::Cursor(zone), out);
        }
    }

    /// Gives the reveal rules an event and takes up what they answer.
    fn feed(&mut self, now: Tick, event: Event<Page>, out: &mut Vec<Command>) {
        for effect in self.reveal.handle(Moment(now.millis()), event) {
            match effect {
                Effect::ShowPage(page) => out.push(Command::Page(PageIntent::Show(page))),
                Effect::Show(target) => self.show(now, target, out),
                Effect::CancelTimer(timer) => out.push(Command::StopTimer(TimerId::Reveal(timer))),
                Effect::StartTimer(timer, ms) => {
                    out.push(Command::StartTimer(TimerId::Reveal(timer), ms));
                }
                Effect::ListenRaw(on) => {
                    if on && !self.listening {
                        out.push(Command::ComingOut);
                    }
                    self.listening = on;
                }
            }
        }
    }
}
