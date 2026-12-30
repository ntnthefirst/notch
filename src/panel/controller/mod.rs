//! The panel without its window. Everything that happens comes in as a
//! call, and what has to be done about it goes out as a list of
//! [`Command`]s for the window to carry out. Nothing here calls Windows, so
//! every rule can be tested with a made-up desktop and a made-up clock.

mod command;
mod content;
mod output;
mod pointer;
#[cfg(test)]
mod tests;

pub use command::{Command, TimerId};
use content::Drawn;
use pointer::Finger;

use super::clock::Tick;
use super::desk::Desk;
use super::gesture::Gestures;
use super::morph::Morph;
use super::placement::Placement;
use super::watch::Watcher;
use crate::geometry::Rect;
use crate::motion::Pace;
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
    finger: Option<Finger>,
    drawn: Drawn,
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
            finger: None,
            drawn: Drawn::default(),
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

    /// The hotkey that hides the panel and brings it back.
    pub fn toggle(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        self.event(now, desk, Event::Toggle)
    }

    /// Something asks for the panel to open on this page.
    pub fn open_page(&mut self, now: Tick, desk: &dyn Desk, page: Page) -> Vec<Command> {
        self.event(now, desk, Event::OpenPage(page))
    }

    /// Something on the panel wants it open, on whatever page it shows.
    pub fn open(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        self.event(now, desk, Event::Open)
    }

    /// The user is done with the panel.
    pub fn close(&mut self, now: Tick, desk: &dyn Desk) -> Vec<Command> {
        self.event(now, desk, Event::Close)
    }

    /// Something wants to be seen on the small notch, or has been.
    pub fn notice(&mut self, now: Tick, desk: &dyn Desk, on: bool) -> Vec<Command> {
        self.event(now, desk, Event::Notice(on))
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

    /// What shows, and why nothing shows when nothing does.
    pub fn state(&self) -> State {
        self.reveal.state()
    }

    /// Whether frames follow each other: the shell is still on its way to
    /// its shape, or something on it moves.
    pub fn is_animating(&self) -> bool {
        self.animating
    }

    /// How fast things move on this desktop.
    pub fn pace(&self) -> Pace {
        self.pace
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

    /// Gives the reveal rules an event and takes up what they answer.
    fn feed(&mut self, now: Tick, event: Event<Page>, out: &mut Vec<Command>) {
        for effect in self.reveal.handle(Moment(now.millis()), event) {
            match effect {
                Effect::ShowPage(page) => out.push(Command::ShowPage(page)),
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
