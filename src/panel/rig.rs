//! A panel on a made-up desktop, with a clock that moves when told. The
//! tests and the stress run drive the real window through this: every
//! message goes the way Windows would send it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::clock::ManualClock;
use super::content::{Content, Scene};
use super::desk::ScriptedDesk;
use super::handler::{TIMERS, timer_number};
use super::host::Panel;
use super::presenter::{LayeredPresenter, Presenter};
use crate::geometry::Rect;
use crate::pages::Input;
use crate::platform::display::Monitor;
use crate::platform::px::PxPoint;
use crate::platform::rawinput::RawMouse;
use crate::platform::window::{self, Message};
use crate::render::{Canvas, Result};
use crate::reveal::Mode;
use crate::settings::pages::Page;
use crate::ui::Needs;

/// Time between two frames on the made-up clock: a 60 Hz screen.
const STEP_MS: u64 = 16;

/// Lets this much time pass for `panel`, a frame at a time. Every timer is
/// rung at every step: the panel ignores the ones it did not ask for, and
/// asks again for the ones that are early.
pub fn pass(panel: &Panel, clock: &ManualClock, ms: u64) {
    let mut left = ms;
    while left > 0 {
        let step = left.min(STEP_MS);
        clock.advance_ms(step);
        left -= step;
        for timer in TIMERS {
            window::send(panel.id(), Message::Timer(timer_number(timer)));
        }
    }
}

/// Moves the cursor, or takes it away, and lets `panel` notice the way it
/// would: the mouse reports that it moved, and the next look at the cursor
/// finds it somewhere else.
pub fn point_at(panel: &Panel, desk: &ScriptedDesk, clock: &ManualClock, cursor: Option<PxPoint>) {
    desk.cursor.set(cursor);
    panel.mouse_reported(RawMouse::default());
    pass(panel, clock, STEP_MS);
}

/// Something on the panel that draws nothing, asks for what a test says,
/// and remembers what it hears.
#[derive(Default)]
pub struct Recorder {
    pub inputs: RefCell<Vec<Input>>,
    pub pages: RefCell<Vec<Page>>,
    pub scenes: RefCell<Vec<Scene>>,
    /// For how many frames the canvas was a new one.
    pub fresh: Cell<u32>,
    /// How often it heard that it is gone from the screen.
    pub hidden: Cell<u32>,
    /// What the frames that come ask for.
    pub needs: Cell<Needs>,
    /// Whether presses belong to something on it.
    pub holds: Cell<bool>,
    /// Drawing fails, as when the display went away.
    pub fails: Cell<bool>,
}

impl Content for Recorder {
    fn draw(&self, _: &Canvas<'_>, scene: &Scene, fresh: bool) -> Result<Needs> {
        self.fresh.set(self.fresh.get() + u32::from(fresh));
        self.scenes.borrow_mut().push(*scene);
        if self.fails.get() {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        Ok(self.needs.get())
    }

    fn drawn(&self, _: &Scene) {}

    fn input(&self, input: Input) -> bool {
        self.inputs.borrow_mut().push(input);
        self.holds.get()
    }

    fn show(&self, page: Page) {
        self.pages.borrow_mut().push(page);
    }

    fn hidden(&self) {
        self.hidden.set(self.hidden.get() + 1);
    }

    fn caret(&self) -> Option<Rect> {
        None
    }
}

pub struct Rig {
    pub panel: Panel,
    pub desk: Rc<ScriptedDesk>,
    pub clock: Rc<ManualClock>,
}

impl Rig {
    /// A panel on a desktop with this monitor. Only ever call this on a
    /// desktop of the test harness: the window is a real one.
    pub fn new(class_name: &str, monitor: Monitor, mode: Mode) -> Result<Self> {
        Self::with_presenter(
            class_name,
            monitor,
            mode,
            Box::new(LayeredPresenter::new()?),
        )
    }

    /// The same, with another way of getting frames on screen.
    pub fn with_presenter(
        class_name: &str,
        monitor: Monitor,
        mode: Mode,
        presenter: Box<dyn Presenter>,
    ) -> Result<Self> {
        let desk = Rc::new(ScriptedDesk::with(monitor));
        let clock = Rc::new(ManualClock::default());
        let panel = Panel::create(class_name, mode, desk.clone(), clock.clone(), presenter)?;
        Ok(Self { panel, desk, clock })
    }

    /// Sends the window a message and returns its answer.
    pub fn send(&self, message: Message) -> Option<isize> {
        window::send(self.panel.id(), message)
    }

    /// Lets this much time pass, a frame at a time.
    pub fn pass(&self, ms: u64) {
        pass(&self.panel, &self.clock, ms);
    }

    /// Moves the cursor, or takes it away, and lets the panel notice.
    pub fn point_at(&self, cursor: Option<PxPoint>) {
        point_at(&self.panel, &self.desk, &self.clock, cursor);
    }

    /// The mouse moves this far up without the cursor going anywhere, as
    /// it does when the cursor is held by the edge of the screen.
    pub fn push_up(&self, distance: i32) {
        self.panel.mouse_reported(RawMouse {
            dx: 0,
            dy: distance.saturating_neg(),
            primary_pressed: false,
        });
    }
}
