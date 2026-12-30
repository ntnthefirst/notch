//! What the window of the panel does with its messages, and how it
//! carries out the commands of the [`Controller`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::backlog::Backlog;
use super::clock::{Clock, Tick};
use super::content::Content;
use super::controller::{Command, Controller, TimerId};
use super::desk::Desk;
use super::drops::Drops;
use super::focus::Borrowed;
use super::keys::Units;
use super::observer::Observer;
use super::presenter::Presenter;
use crate::pages::Input;
use crate::platform::dragdrop::DropRegistration;
use crate::platform::px::PxPoint;
use crate::platform::rawinput;
use crate::platform::window::{self, Handler, Message, WindowId, reply};
use crate::reveal::{State, Timer};
use crate::shelf::payload::Offer;

/// The message a second start of the app sends to the first.
pub(super) const REVEAL: u32 = 1;
/// The message the test tooling asks the state with.
#[cfg(feature = "dev")]
pub const PROBE: u32 = 2;

/// The numbers the timers of the window go by.
pub(super) const TIMERS: [TimerId; 7] = [
    TimerId::Reveal(Timer::Dwell),
    TimerId::Reveal(Timer::Rest),
    TimerId::Reveal(Timer::Close),
    TimerId::Reveal(Timer::Hide),
    TimerId::Frame,
    TimerId::Content,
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
pub(super) struct Core {
    pub(super) controller: RefCell<Controller>,
    /// What the controller asked for and is still to be done.
    pub(super) backlog: Backlog<Command>,
    pub(super) presenter: RefCell<Box<dyn Presenter>>,
    pub(super) keyboard: RefCell<Borrowed>,
    /// What stands on the panel.
    pub(super) content: RefCell<Option<Rc<dyn Content>>>,
    /// Whether it was drawn since the panel came on screen.
    pub(super) content_on: Cell<bool>,
    /// The canvas is another one than what stands on the panel last drew
    /// on.
    pub(super) canvas_new: Cell<bool>,
    /// The pointer is over the window, which hears when it leaves.
    pub(super) hovered: Cell<bool>,
    pub(super) units: RefCell<Units>,
    pub(super) observer: RefCell<Option<Rc<dyn Observer>>>,
    /// What the observer was last told that shows.
    pub(super) told: Cell<State>,
    /// Keeps the window open to drags from other programs. It has to go
    /// before the window does: only a window that exists can let go of it.
    pub(super) registration: RefCell<Option<DropRegistration>>,
    pub(super) taker: RefCell<Option<Rc<dyn Drops>>>,
    /// What the drag that is over the window carries.
    pub(super) offer: RefCell<Option<Offer>>,
    pub(super) desk: Rc<dyn Desk>,
    pub(super) clock: Rc<dyn Clock>,
    pub(super) on_screen: Cell<bool>,
    /// Windows would not deliver the reports of the mouse when asked.
    pub(super) mouse_refused: Cell<bool>,
    #[cfg(feature = "dev")]
    pub(super) stats: Cell<FrameStats>,
}

impl Core {
    /// Lets the controller act and carries out what it asks. The controller
    /// is let go of first: carrying out a command can make Windows send the
    /// next message before it returns. What the controller asks for then
    /// waits until the older commands are done.
    pub(super) fn drive(
        &self,
        window: WindowId,
        act: impl FnOnce(&mut Controller, Tick, &dyn Desk) -> Vec<Command>,
    ) {
        let carry = |command| self.carry_out(window, command);
        if !self.backlog.work_off(self.ask(act), carry) {
            // A call further out is at work and finishes this one too.
            return;
        }
        if self.mouse_refused.take() {
            // Without the reports of the mouse nothing would end its rest.
            // Act as if it just stirred: the panel reads the cursor on its
            // timer for a while, and then asks for the reports again.
            let stirred = self.ask(|controller, now, desk| {
                controller.raw_mouse(now, desk, rawinput::RawMouse::default())
            });
            self.backlog.work_off(stirred, carry);
        }
        self.report();
    }

    /// What shows, and why nothing shows when nothing does.
    pub(super) fn state(&self) -> State {
        self.controller
            .try_borrow()
            .map_or(State::Hidden, |controller| controller.state())
    }

    /// Tells the observer when what shows is no longer what it was told.
    fn report(&self) {
        let Ok(state) = self.controller.try_borrow().map(|c| c.state()) else {
            return;
        };
        if self.told.replace(state) != state {
            if let Some(observer) = self.observer() {
                observer.state(state);
            }
        }
    }

    /// Says that the panel may come out next.
    pub(super) fn coming_out(&self) {
        if let Some(observer) = self.observer() {
            observer.coming_out();
        }
    }

    fn observer(&self) -> Option<Rc<dyn Observer>> {
        self.observer.try_borrow().ok()?.clone()
    }

    /// Stops taking drags from other programs.
    pub(super) fn refuse_drops(&self) {
        let registration = match self.registration.try_borrow_mut() {
            Ok(mut registration) => registration.take(),
            Err(_) => None,
        };
        drop(registration);
    }

    /// What the controller wants done. Nothing while it is busy with an
    /// earlier message, which then already covers what there is to do.
    fn ask(
        &self,
        act: impl FnOnce(&mut Controller, Tick, &dyn Desk) -> Vec<Command>,
    ) -> Vec<Command> {
        let now = self.clock.now();
        match self.controller.try_borrow_mut() {
            Ok(mut controller) => act(&mut controller, now, &*self.desk),
            Err(_) => Vec::new(),
        }
    }

    fn carry_out(&self, window: WindowId, command: Command) {
        match command {
            // A timer that Windows refuses leaves the panel where it is.
            // There is nobody to tell and nothing to undo.
            Command::StartTimer(timer, ms) => {
                let _ = window::start_timer(window, timer_number(timer), ms);
            }
            Command::StopTimer(timer) => window::stop_timer(window, timer_number(timer)),
            Command::ListenRaw(true) => {
                if rawinput::listen_to_mouse(window).is_err() {
                    self.mouse_refused.set(true);
                }
            }
            Command::ListenRaw(false) => {
                let _ = rawinput::stop_listening_to_mouse();
            }
            Command::Present(frame) => self.present(window, &frame),
            Command::Hide => self.leave_screen(window),
            Command::Capture(true) => window::capture_pointer(window),
            Command::Capture(false) => window::release_pointer(),
            Command::ShowPage(page) => {
                if let Some(content) = self.content() {
                    content.show(page);
                }
            }
            Command::MiddleClick(at) => {
                self.input(Input::MiddleClick(at));
            }
            Command::ReturnKeyboard => self.return_keyboard(window),
            Command::ComingOut => self.coming_out(),
        }
    }

    pub(super) fn take_keyboard(&self, window: WindowId) -> bool {
        if self.state() != State::Open {
            return false;
        }
        let Ok(mut keyboard) = self.keyboard.try_borrow_mut() else {
            return false;
        };
        keyboard.take(&*self.desk, window)
    }

    pub(super) fn return_keyboard(&self, window: WindowId) {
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
            Some(TimerId::Content) => {
                window::stop_timer(window, number);
                self.drive(window, |controller, now, _| controller.content_due(now));
            }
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
        if !active {
            self.input(Input::Blur);
        }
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
        match self.controller.try_borrow().map(|c| c.state()) {
            Ok(State::Hidden) => 1,
            Ok(State::Small) => 2,
            Ok(State::Open) => 3,
            Ok(State::Tucked) => 4,
            Ok(State::Suppressed) => 5,
            Err(_) => 0,
        }
    }
}

impl Core {
    /// What the user does. Returns whether the message was that.
    fn user(&self, window: WindowId, message: Message) -> bool {
        match message {
            Message::Pointer(event, at) => self.pointer(window, event, at),
            Message::PointerLeft => self.pointer_left(),
            Message::Wheel(axis, delta, at) => self.wheel(axis, delta, at),
            Message::Touch(touch, at) => self.touch(window, touch, at),
            Message::TouchLeft => self.touch_left(),
            // Taken, so that Windows makes no mouse of it.
            Message::OtherTouch => {}
            Message::CaptureLost => self.capture_lost(),
            Message::KeyDown(code) => self.key_down(code),
            Message::KeyUp(code) => self.key_up(code),
            Message::Char(unit) => self.typed(unit),
            Message::Compose(compose) => self.composes(window, compose),
            Message::Dismissed => self.drive(window, Controller::close),
            _ => return false,
        }
        true
    }

    /// The mouse reported something, also when it is elsewhere.
    fn raw_input(&self, window: WindowId, handle: isize) {
        if let Some(report) = rawinput::read_mouse(handle) {
            self.drive(window, |controller, now, desk| {
                controller.raw_mouse(now, desk, report)
            });
        }
    }
}

impl Handler for Core {
    fn message(&self, window: WindowId, message: Message) -> Option<isize> {
        if self.user(window, message) {
            return Some(0);
        }
        match message {
            Message::HitTest(at) => return Some(self.hit(at)),
            Message::MouseActivate => return Some(reply::DO_NOT_ACTIVATE),
            Message::RawInput(handle) => {
                self.raw_input(window, handle);
                // Windows frees the report when it gets the message back.
                return None;
            }
            Message::Timer(number) => self.timer(window, number),
            Message::SurroundingsChanged => {
                self.drive(window, Controller::surroundings);
                return None;
            }
            Message::Activated(active) => {
                self.activated(window, active);
                return None;
            }
            Message::GetObject(wparam, lparam) => {
                return self.content()?.object(window, wparam, lparam);
            }
            Message::Close => {
                self.refuse_drops();
                window::destroy(window);
            }
            Message::Destroyed => {
                let _ = rawinput::stop_listening_to_mouse();
                window::quit_loop(0);
            }
            Message::App(REVEAL, ..) => {
                self.coming_out();
                self.drive(window, Controller::reveal);
            }
            #[cfg(feature = "dev")]
            Message::App(PROBE, ..) => return Some(self.probe()),
            _ => return None,
        }
        Some(0)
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
