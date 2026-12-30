//! The panel as the rest of the app sees it: a window on a desktop, and
//! the requests it takes.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use super::backlog::Backlog;
use super::clock::{Clock, Tick};
use super::content::Content;
use super::controller::{Command, Controller};
use super::desk::Desk;
use super::drops::{self, Drops};
use super::focus::Borrowed;
use super::handler::{Core, REVEAL};
use super::keys::Units;
use super::observer::Observer;
use super::presenter::Presenter;
use super::remote::Remote;
use crate::platform::dragdrop::{DropRegistration, Ole};
use crate::platform::rawinput;
use crate::platform::window::{self, Class, Window, WindowId};
use crate::render::Result;
use crate::reveal::{Mode, State};
use crate::settings::Settings;
use crate::settings::general;
use crate::settings::pages::Page;

/// Asks the instance that already runs to show itself. Returns whether one
/// was found on this desktop.
pub fn reveal_running(class_name: &str) -> bool {
    window::find(class_name).is_some_and(|running| window::post(running, REVEAL, 0, 0).is_ok())
}

/// The mode the reveal rules run in, as the settings name it.
pub fn mode_of(settings: &Settings) -> Mode {
    match settings.general.mode {
        general::Mode::AutoHide => Mode::AutoHide,
        general::Mode::AlwaysVisible => Mode::AlwaysVisible,
    }
}

/// The panel and its window. It lives on the thread that created it, and
/// that thread has to run the message loop.
pub struct Panel {
    core: Rc<Core>,
    window: Window,
    /// There once the window took drops. Declared after the window, which
    /// has to be destroyed before its thread leaves OLE.
    ole: OnceCell<Ole>,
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
            backlog: Backlog::default(),
            presenter: RefCell::new(presenter),
            keyboard: RefCell::new(Borrowed::default()),
            content: RefCell::new(None),
            content_on: Cell::new(false),
            canvas_new: Cell::new(true),
            hovered: Cell::new(false),
            units: RefCell::new(Units::default()),
            observer: RefCell::new(None),
            told: Cell::new(State::Hidden),
            registration: RefCell::new(None),
            taker: RefCell::new(None),
            offer: RefCell::new(None),
            desk,
            clock,
            on_screen: Cell::new(false),
            mouse_refused: Cell::new(false),
            #[cfg(feature = "dev")]
            stats: Cell::default(),
        });
        let window = Window::overlay(Class::register(class_name)?, core.clone())?;
        let panel = Self {
            core,
            window,
            ole: OnceCell::new(),
        };
        panel.drive(|controller, now, desk| controller.start(now, desk));
        Ok(panel)
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    /// What stands on the panel from now on.
    pub fn connect(&self, content: Rc<dyn Content>) {
        self.core.content.replace(Some(content));
        // A panel that shows has nothing on it yet.
        self.drive(|controller, now, _| controller.redraw(now));
    }

    /// Takes away what stands on the panel. It hears that it is gone from
    /// the screen when it was there.
    pub fn disconnect(&self) {
        self.core.content_gone();
        self.core.content.replace(None);
    }

    /// A way to reach the panel for what stands on it.
    pub fn remote(&self) -> Remote {
        Remote {
            core: Rc::downgrade(&self.core),
            window: self.id(),
        }
    }

    /// Who hears what the panel is about to do, and what shows from now
    /// on. What shows at this moment is not told: ask [`Panel::state`].
    pub fn observe(&self, observer: Rc<dyn Observer>) {
        self.core.told.set(self.state());
        self.core.observer.replace(Some(observer));
    }

    /// Lets other programs drag files and text to the panel, and hands
    /// them to `taker`. Until this is called a drag does not find the
    /// panel at all.
    pub fn accept_drops(&self, taker: Rc<dyn Drops>) -> Result<()> {
        let ole = Ole::initialise()?;
        let ole = self.ole.get_or_init(|| ole);
        // A window takes one registration: an earlier one goes first.
        self.core.refuse_drops();
        self.core.taker.replace(Some(taker));
        let handler = drops::handler(Rc::downgrade(&self.core), self.id());
        let registration = DropRegistration::register(self.id().hwnd(), handler, ole)?;
        self.core.registration.replace(Some(registration));
        Ok(())
    }

    /// The hotkey that hides the panel and brings it back.
    pub fn toggle(&self) {
        self.core.coming_out();
        self.drive(|controller, now, desk| controller.toggle(now, desk));
    }

    /// Opens the panel on this page.
    pub fn open_page(&self, page: Page) {
        self.core.coming_out();
        self.drive(|controller, now, desk| controller.open_page(now, desk, page));
    }

    /// A full-screen app came to the front (`true`) or went away.
    pub fn full_screen(&self, on: bool) {
        self.drive(|controller, now, desk| controller.full_screen(now, desk, on));
    }

    /// Shows the small notch when nothing shows, as a second start does.
    pub fn reveal(&self) {
        self.core.coming_out();
        self.drive(|controller, now, desk| controller.reveal(now, desk));
    }

    /// Takes over the settings that concern the window, at once.
    pub fn apply_settings(&self, settings: &Settings) {
        let mode = mode_of(settings);
        self.drive(|controller, now, desk| controller.set_mode(now, desk, mode));
    }

    /// Takes the keyboard for a page that needs typing, remembering the
    /// window that had it. Only an open panel can: Windows allows it right
    /// after a click or a shortcut, and refuses otherwise. Returns whether
    /// the panel has the keyboard now.
    pub fn take_focus_for_typing(&self) -> bool {
        self.core.take_keyboard(self.id())
    }

    /// Gives the keyboard back to the window it was taken from.
    pub fn give_focus_back(&self) {
        self.core.return_keyboard(self.id());
    }

    /// What shows, and why nothing shows when nothing does.
    pub fn state(&self) -> State {
        self.core.state()
    }

    fn drive(&self, act: impl FnOnce(&mut Controller, Tick, &dyn Desk) -> Vec<Command>) {
        self.core.drive(self.id(), act);
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        // The window is still there, which letting go of drags needs.
        self.core.refuse_drops();
        // The mouse reports are asked for by the process, not the window:
        // they would outlive it.
        let _ = rawinput::stop_listening_to_mouse();
    }
}

#[cfg(feature = "dev")]
impl Panel {
    /// How long drawing has taken so far.
    pub fn frame_stats(&self) -> super::handler::FrameStats {
        self.core.stats.get()
    }

    /// The same, and the count starts again from nothing.
    pub fn take_frame_stats(&self) -> super::handler::FrameStats {
        self.core.stats.take()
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

    /// A step of a drag from another program, as if Windows had delivered
    /// it. Returns what that program would be told.
    pub fn dragged(
        &self,
        event: crate::platform::dragdrop::DropEvent,
    ) -> crate::shelf::payload::Feedback {
        self.core.dragged(self.id(), event)
    }

    /// A report of the mouse, as if Windows had delivered it. A real one
    /// cannot be made up: it only exists inside Windows.
    pub fn mouse_reported(&self, report: rawinput::RawMouse) {
        self.drive(|controller, now, desk| controller.raw_mouse(now, desk, report));
    }
}
