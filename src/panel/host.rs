//! The panel on a desktop: a window, the messages it gets, and the
//! commands of the [`Controller`] carried out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::clock::{Clock, Tick};
use super::controller::{Command, Controller, TimerId};
use super::desk::Desk;
use super::focus::Borrowed;
use super::intents::Intents;
use super::presenter::{Frame, Presenter};
use crate::platform::px::{PxPoint, PxRect};
use crate::platform::rawinput;
use crate::platform::window::{self, Class, Handler, Message, Window, WindowId, reply};
use crate::render::Result;
use crate::reveal::{Mode, State, Timer};
use crate::settings::Settings;
use crate::settings::general;
use crate::settings::pages::Page;

/// The message a second start of the app sends to the first.
const REVEAL: u32 = 1;
/// The message the test tooling asks the state with.
#[cfg(feature = "dev")]
pub const PROBE: u32 = 2;

/// The numbers the timers of the window go by.
pub(super) const TIMERS: [TimerId; 6] = [
    TimerId::Reveal(Timer::Dwell),
    TimerId::Reveal(Timer::Rest),
    TimerId::Reveal(Timer::Close),
    TimerId::Reveal(Timer::Hide),
    TimerId::Frame,
    TimerId::Poll,
];

/// The number of a timer: its place in the list, counted from one.
pub(super) fn timer_number(timer: TimerId) -> usize {
    TIMERS
        .iter()
        .position(|known| *known == timer)
        .map_or(0, |index| index + 1)
}

fn timer_of(number: usize) -> Option<TimerId> {
    TIMERS.get(number.checked_sub(1)?).copied()
}

/// Asks the instance that already runs to show itself. Returns whether one
/// was found on this desktop.
pub fn reveal_running(class_name: &str) -> bool {
    window::find(class_name).is_some_and(|running| window::post(running, REVEAL, 0, 0).is_ok())
}

/// How long drawing took, for the test tooling.
#[cfg(feature = "dev")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub frames: u32,
    pub total: std::time::Duration,
    pub longest: std::time::Duration,
}

/// Everything the window procedure needs. Shared between the window, which
/// calls it with messages, and the [`Panel`], which calls it with requests.
struct Core {
    controller: RefCell<Controller>,
    presenter: RefCell<Box<dyn Presenter>>,
    keyboard: RefCell<Borrowed>,
    intents: RefCell<Option<Rc<dyn Intents>>>,
    desk: Rc<dyn Desk>,
    clock: Rc<dyn Clock>,
    on_screen: Cell<bool>,
    #[cfg(feature = "dev")]
    stats: Cell<FrameStats>,
}

impl Core {
    /// Lets the controller act and carries out what it asks. The controller
    /// is let go of first: carrying out a command can make Windows send the
    /// next message before it returns.
    fn drive(
        &self,
        window: WindowId,
        act: impl FnOnce(&mut Controller, Tick, &dyn Desk) -> Vec<Command>,
    ) {
        let now = self.clock.now();
        let Ok(mut controller) = self.controller.try_borrow_mut() else {
            return;
        };
        let commands = act(&mut controller, now, &*self.desk);
        drop(controller);
        for command in commands {
            self.carry_out(window, command);
        }
    }

    fn carry_out(&self, window: WindowId, command: Command) {
        match command {
            // A timer or the mouse that Windows refuses leaves the panel
            // where it is. There is nobody to tell and nothing to undo.
            Command::StartTimer(timer, ms) => {
                let _ = window::start_timer(window, timer_number(timer), ms);
            }
            Command::StopTimer(timer) => window::stop_timer(window, timer_number(timer)),
            Command::ListenRaw(true) => {
                let _ = rawinput::listen_to_mouse(window);
            }
            Command::ListenRaw(false) => {
                let _ = rawinput::stop_listening_to_mouse();
            }
            Command::Present(frame) => self.present(window, &frame),
            Command::Hide => {
                window::hide(window);
                self.on_screen.set(false);
                self.release_surface();
            }
            Command::Capture(true) => window::capture_pointer(window),
            Command::Capture(false) => window::release_pointer(),
            Command::Page(intent) => {
                if let Some(sink) = self.sink() {
                    sink.page(intent);
                }
            }
            Command::Media(intent) => {
                if let Some(sink) = self.sink() {
                    sink.media(intent);
                }
            }
            Command::ReturnKeyboard => self.return_keyboard(window),
        }
    }

    fn sink(&self) -> Option<Rc<dyn Intents>> {
        self.intents.try_borrow().ok()?.clone()
    }

    fn present(&self, window: WindowId, frame: &Frame) {
        #[cfg(feature = "dev")]
        let started = std::time::Instant::now();
        let Ok(mut presenter) = self.presenter.try_borrow_mut() else {
            return;
        };
        if presenter.present(window, frame).is_err() {
            // Whatever broke, the next frame starts from nothing.
            presenter.release();
            return;
        }
        drop(presenter);
        #[cfg(feature = "dev")]
        self.count_frame(started.elapsed());
        if !self.on_screen.replace(true) {
            window::show_without_activating(window);
            let _ = window::place_on_top(window, PxRect::at(frame.origin, frame.size));
        }
    }

    fn release_surface(&self) {
        if let Ok(mut presenter) = self.presenter.try_borrow_mut() {
            presenter.release();
        }
    }

    #[cfg(feature = "dev")]
    fn count_frame(&self, took: std::time::Duration) {
        let mut stats = self.stats.get();
        stats.frames += 1;
        stats.total += took;
        stats.longest = stats.longest.max(took);
        self.stats.set(stats);
    }

    fn return_keyboard(&self, window: WindowId) {
        // Giving the keyboard away makes Windows tell this window so before
        // the call returns, which finds the record still in use.
        if let Ok(mut keyboard) = self.keyboard.try_borrow_mut() {
            keyboard.give_back(&*self.desk, window);
        }
    }

    fn timer(&self, window: WindowId, number: usize) {
        match timer_of(number) {
            Some(TimerId::Reveal(timer)) => {
                // These fire once; Windows would repeat them.
                window::stop_timer(window, number);
                self.drive(window, |controller, now, desk| {
                    controller.timer(now, desk, timer)
                });
            }
            Some(TimerId::Frame) => self.drive(window, |controller, now, _| controller.frame(now)),
            Some(TimerId::Poll) => {
                self.drive(window, |controller, now, desk| controller.look(now, desk));
            }
            None => {}
        }
    }

    fn activated(&self, window: WindowId, active: bool) {
        // Told while the panel itself is giving the keyboard back, the
        // record is in use and already up to date.
        if let (false, Ok(mut keyboard)) = (active, self.keyboard.try_borrow_mut()) {
            keyboard.lost();
        }
        self.drive(window, |controller, now, desk| {
            controller.focus(now, desk, active)
        });
    }

    fn hit(&self, at: PxPoint) -> isize {
        let now = self.clock.now();
        let on_shell = self
            .controller
            .try_borrow()
            .is_ok_and(|controller| controller.on_shell(now, at));
        if on_shell {
            reply::ON_THE_WINDOW
        } else {
            reply::NOTHING_HERE
        }
    }

    #[cfg(feature = "dev")]
    fn probe(&self) -> isize {
        let state = self.controller.try_borrow().map(|c| c.state());
        match state {
            Ok(State::Hidden) => 1,
            Ok(State::Small) => 2,
            Ok(State::Open) => 3,
            Ok(State::Tucked) => 4,
            Ok(State::Suppressed) => 5,
            Err(_) => 0,
        }
    }
}

impl Handler for Core {
    fn message(&self, window: WindowId, message: Message) -> Option<isize> {
        match message {
            Message::HitTest(at) => return Some(self.hit(at)),
            Message::MouseActivate => return Some(reply::DO_NOT_ACTIVATE),
            Message::Pointer(event, at) => {
                self.drive(window, |controller, now, desk| {
                    controller.pointer(now, desk, event, at)
                });
            }
            Message::Wheel(axis, delta) => {
                self.drive(window, |controller, now, _| {
                    controller.wheel(now, axis, delta)
                });
            }
            Message::CaptureLost => {
                if let Ok(mut controller) = self.controller.try_borrow_mut() {
                    controller.capture_lost();
                }
            }
            Message::RawInput(handle) => {
                if let Some(report) = rawinput::read_mouse(handle) {
                    self.drive(window, |controller, now, desk| {
                        controller.raw_mouse(now, desk, report)
                    });
                }
                // Windows frees the report when it gets the message back.
                return None;
            }
            Message::Timer(number) => self.timer(window, number),
            Message::SurroundingsChanged => {
                self.drive(window, |controller, now, desk| {
                    controller.surroundings(now, desk)
                });
                return None;
            }
            Message::Activated(active) => {
                self.activated(window, active);
                return None;
            }
            Message::Close => window::destroy(window),
            Message::Destroyed => {
                let _ = rawinput::stop_listening_to_mouse();
                window::quit_loop(0);
            }
            Message::App(REVEAL, ..) => {
                self.drive(window, |controller, now, desk| controller.reveal(now, desk));
            }
            #[cfg(feature = "dev")]
            Message::App(PROBE, ..) => return Some(self.probe()),
            Message::App(..) | Message::Other => return None,
        }
        Some(0)
    }
}

/// The panel and its window. It lives on the thread that created it, and
/// that thread has to run the message loop.
pub struct Panel {
    core: Rc<Core>,
    window: Window,
}

impl Panel {
    /// Creates the window, hidden, and shows what `mode` asks for.
    pub fn create(
        class_name: &str,
        mode: Mode,
        desk: Rc<dyn Desk>,
        clock: Rc<dyn Clock>,
        presenter: Box<dyn Presenter>,
    ) -> Result<Self> {
        let core = Rc::new(Core {
            controller: RefCell::new(Controller::new(mode)),
            presenter: RefCell::new(presenter),
            keyboard: RefCell::new(Borrowed::default()),
            intents: RefCell::new(None),
            desk,
            clock,
            on_screen: Cell::new(false),
            #[cfg(feature = "dev")]
            stats: Cell::new(FrameStats::default()),
        });
        let window = Window::overlay(Class::register(class_name)?, core.clone())?;
        let panel = Self { core, window };
        panel.drive(|controller, now, desk| controller.start(now, desk));
        Ok(panel)
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    /// Where page changes and wishes for the music go from now on.
    pub fn connect(&self, intents: Rc<dyn Intents>) {
        self.core.intents.replace(Some(intents));
    }

    /// The hotkey that hides the panel and brings it back.
    pub fn toggle(&self) {
        self.drive(|controller, now, desk| controller.toggle(now, desk));
    }

    /// Opens the panel on this page.
    pub fn open_page(&self, page: Page) {
        self.drive(|controller, now, desk| controller.open_page(now, desk, page));
    }

    /// A full-screen app came to the front (`true`) or went away.
    pub fn full_screen(&self, on: bool) {
        self.drive(|controller, now, desk| controller.full_screen(now, desk, on));
    }

    /// Shows the small notch when nothing shows, as a second start does.
    pub fn reveal(&self) {
        self.drive(|controller, now, desk| controller.reveal(now, desk));
    }

    /// Takes over the settings that concern the window, at once.
    pub fn apply_settings(&self, settings: &Settings) {
        let mode = match settings.general.mode {
            general::Mode::AutoHide => Mode::AutoHide,
            general::Mode::AlwaysVisible => Mode::AlwaysVisible,
        };
        self.drive(|controller, now, desk| controller.set_mode(now, desk, mode));
    }

    /// Takes the keyboard for a page that needs typing, remembering the
    /// window that had it. Only an open panel can: Windows allows it right
    /// after a click or a shortcut, and refuses otherwise. Returns whether
    /// the panel has the keyboard now.
    pub fn take_focus_for_typing(&self) -> bool {
        if self.state() != State::Open {
            return false;
        }
        let Ok(mut keyboard) = self.core.keyboard.try_borrow_mut() else {
            return false;
        };
        keyboard.take(&*self.core.desk, self.id())
    }

    /// Gives the keyboard back to the window it was taken from.
    pub fn give_focus_back(&self) {
        self.core.return_keyboard(self.id());
    }

    /// What shows, and why nothing shows when nothing does.
    pub fn state(&self) -> State {
        self.core
            .controller
            .try_borrow()
            .map_or(State::Hidden, |controller| controller.state())
    }

    fn drive(&self, act: impl FnOnce(&mut Controller, Tick, &dyn Desk) -> Vec<Command>) {
        self.core.drive(self.id(), act);
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        // The mouse reports are asked for by the process, not the window:
        // they would outlive it.
        let _ = rawinput::stop_listening_to_mouse();
    }
}

#[cfg(feature = "dev")]
impl Panel {
    /// How long drawing has taken so far.
    pub fn frame_stats(&self) -> FrameStats {
        self.core.stats.get()
    }

    /// Whether the shell is still moving.
    pub fn is_animating(&self) -> bool {
        self.core
            .controller
            .try_borrow()
            .is_ok_and(|controller| controller.is_animating())
    }

    /// Where the panel is on the desktop.
    pub fn placement(&self) -> Option<super::placement::Placement> {
        self.core
            .controller
            .try_borrow()
            .ok()
            .and_then(|controller| controller.placement())
    }

    /// A report of the mouse, as if Windows had delivered it. A real one
    /// cannot be made up: it only exists inside Windows.
    pub fn mouse_reported(&self, report: rawinput::RawMouse) {
        self.drive(|controller, now, desk| controller.raw_mouse(now, desk, report));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_timer_has_a_number_of_its_own_that_leads_back_to_it() {
        for timer in TIMERS {
            let number = timer_number(timer);
            assert!(number > 0);
            assert_eq!(timer_of(number), Some(timer));
        }
        assert_eq!(timer_of(0), None);
        assert_eq!(timer_of(TIMERS.len() + 1), None);
    }
}
