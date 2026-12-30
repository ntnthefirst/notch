//! What every test of the running app needs: a hidden desktop, the app on
//! it, and the ways Windows and the user would reach it.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::{PoisonError, RwLock};

use notch::app::running::{Parts, Running};
use notch::dev::desktop::IsolatedDesktop;
use notch::geometry::Point;
use notch::panel::clock::ManualClock;
use notch::panel::desk::ScriptedDesk;
use notch::panel::presenter::LayeredPresenter;
use notch::panel::{Drops, Intents, MediaIntent, PageIntent, rig};
use notch::platform::display::Monitor;
use notch::platform::px::{PxPoint, PxRect};
use notch::platform::service_window::ServiceWindow;
use notch::platform::window::{self, WindowId};
use notch::ports::Fakes;
use notch::profile::Profile;
use notch::reveal::State;
use notch::settings::Settings;
use notch::shelf::payload::{Feedback, Offer, Payload};
use notch::shelf::targets::Action;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::{GetRegisteredRawInputDevices, RAWINPUTDEVICE};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const FULL_HD: PxRect = PxRect::new(0, 0, 1920, 1080);
/// Places on a full HD monitor without scaling.
pub const ON_EDGE: PxPoint = PxPoint::new(960, 0);
pub const FAR_AWAY: PxPoint = PxPoint::new(200, 800);
/// Long enough for any animation to come to rest.
pub const SETTLE_MS: u64 = 1500;

/// The tests of this suite share a process, and Windows counts what a
/// process holds for all of it. So a test that counts runs alone, and the
/// others run side by side.
static SIDE_BY_SIDE: RwLock<()> = RwLock::new(());

/// Runs a test on a desktop of its own.
pub fn on_a_hidden_desktop(test: impl FnOnce() + Send) {
    let _with_others = SIDE_BY_SIDE.read().unwrap_or_else(PoisonError::into_inner);
    IsolatedDesktop::create().unwrap().run(test).unwrap();
}

/// The same, while no other test of this suite runs.
pub fn alone_on_a_hidden_desktop(test: impl FnOnce() + Send) {
    let _nobody_else = SIDE_BY_SIDE.write().unwrap_or_else(PoisonError::into_inner);
    IsolatedDesktop::create().unwrap().run(test).unwrap();
}

/// Whether the reports of the mouse are delivered to `window`. A process
/// has them delivered to one window at a time, and the tests share the
/// process: a "no" can also mean that another test asked after this one.
pub fn mouse_reports_go_to(window: WindowId) -> bool {
    let mut devices = [RAWINPUTDEVICE::default(); 8];
    let mut room = devices.len() as u32;
    let size = size_of::<RAWINPUTDEVICE>() as u32;
    // SAFETY: the buffer has room for as many entries as `room` says, each
    // of the size passed.
    let found =
        unsafe { GetRegisteredRawInputDevices(Some(devices.as_mut_ptr()), &mut room, size) };
    assert_ne!(found, u32::MAX, "the list of devices could not be read");
    devices
        .iter()
        .take(found as usize)
        .any(|device| device.hwndTarget == window.hwnd())
}

/// A test profile of its own for each test. Its folder only gives it its
/// names: nothing is written there.
pub fn profile(test: &str) -> Profile {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("app-tests")
        .join(format!("{}-{test}", std::process::id()));
    Profile::test(&folder)
}

/// What the pages would hear from the panel.
#[derive(Default)]
pub struct Heard {
    pub pages: RefCell<Vec<PageIntent>>,
}

impl Intents for Heard {
    fn page(&self, intent: PageIntent) {
        self.pages.borrow_mut().push(intent);
    }

    fn media(&self, _: MediaIntent) {}
}

/// Takes every drop as a copy and remembers it, and the files that come
/// without a drag too.
#[derive(Default)]
pub struct Taken {
    pub hovers: RefCell<Vec<(Offer, Point)>>,
    pub left: RefCell<u32>,
    pub drops: RefCell<Vec<(Payload, Point)>>,
    pub handed: RefCell<Vec<Action>>,
    /// Set to have no place for files that come without a drag.
    pub no_place: Cell<bool>,
}

impl Drops for Taken {
    fn hover(&self, offer: &Offer, at: Point) -> Feedback {
        self.hovers.borrow_mut().push((offer.clone(), at));
        Feedback::Copy
    }

    fn left(&self) {
        *self.left.borrow_mut() += 1;
    }

    fn dropped(&self, payload: Payload, at: Point) -> Feedback {
        self.drops.borrow_mut().push((payload, at));
        Feedback::Copy
    }

    fn takes_files(&self) -> bool {
        !self.no_place.get()
    }

    fn handed(&self, action: Action) {
        self.handed.borrow_mut().push(action);
    }
}

/// The app on a full HD monitor, with nothing showing.
pub struct App {
    pub running: Running,
    pub profile: Profile,
    pub desk: Rc<ScriptedDesk>,
    pub clock: Rc<ManualClock>,
    pub heard: Rc<Heard>,
    pub taken: Rc<Taken>,
}

impl App {
    /// Only ever call this on a desktop of the test harness.
    pub fn start(test: &str) -> Self {
        let profile = profile(test);
        let desk = Rc::new(ScriptedDesk::with(Monitor {
            bounds: FULL_HD,
            work: FULL_HD,
            dpi: 96,
        }));
        let clock = Rc::new(ManualClock::default());
        let taken = Rc::new(Taken::default());
        let parts = Parts {
            desk: desk.clone(),
            clock: clock.clone(),
            presenter: Box::new(LayeredPresenter::new().unwrap()),
            drops: taken.clone(),
        };
        let running = Running::start(&profile, &Settings::default(), parts).unwrap();
        let heard = Rc::new(Heard::default());
        running.panel().connect(heard.clone());
        Self {
            running,
            profile,
            desk,
            clock,
            heard,
            taken,
        }
    }

    pub fn fakes(&self) -> &Fakes {
        self.running.fakes().unwrap()
    }

    pub fn state(&self) -> State {
        self.running.panel().state()
    }

    pub fn panel_window(&self) -> WindowId {
        self.running.panel().id()
    }

    /// The class of the hidden window that Windows and the shell report to.
    pub fn service_class(&self) -> String {
        ServiceWindow::class_for(self.profile.window_class())
    }

    /// Queues a message for the service window, as Windows and the shell
    /// do.
    pub fn post(&self, message: u32, wparam: usize, lparam: isize) {
        let service = window::find(&self.service_class()).unwrap();
        // SAFETY: the values are plain numbers, and the window is one of
        // this thread.
        unsafe { PostMessageW(service.hwnd(), message, WPARAM(wparam), LPARAM(lparam)) }.unwrap();
    }

    /// The same, and lets the app handle what waits.
    pub fn deliver(&self, message: u32, wparam: usize, lparam: isize) {
        self.post(message, wparam, lparam);
        assert_eq!(window::pump(), None);
    }

    /// Lets this much time pass, a frame at a time.
    pub fn pass(&self, ms: u64) {
        rig::pass(self.running.panel(), &self.clock, ms);
    }

    /// Moves the cursor and lets the panel notice.
    pub fn point_at(&self, cursor: PxPoint) {
        rig::point_at(self.running.panel(), &self.desk, &self.clock, Some(cursor));
    }
}
