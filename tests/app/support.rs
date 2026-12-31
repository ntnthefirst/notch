//! What every test of the running app needs: a hidden desktop, the app on
//! it, and the ways Windows and the user would reach it.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

use notch::app::look::Look;
use notch::app::parts::glass::Glass;
use notch::app::running::{Parts, Running};
use notch::app::stage::Stage;
use notch::calendar::entry::DateOrder;
use notch::dev::desktop::IsolatedDesktop;
use notch::geometry::Point;
use notch::hotkeys::Action as Shortcut;
use notch::look::{Chooser, Facts, Look as Surface};
use notch::pages::{Context, Host};
use notch::panel::clock::ManualClock;
use notch::panel::desk::ScriptedDesk;
use notch::panel::glass::GlassPresenter;
use notch::panel::presenter::{Drawing, Frame, Presenter};
use notch::panel::rig::Recorder;
use notch::panel::{Drops, rig};
use notch::platform::display::Monitor;
use notch::platform::message::{Button, Message, PointerEvent};
use notch::platform::px::{PxPoint, PxRect};
use notch::platform::service_window::{ServiceWindow, message};
use notch::platform::window::{self, WindowId};
use notch::ports::Fakes;
use notch::profile::Profile;
use notch::render::{Canvas, Result};
use notch::reveal::State;
use notch::settings::Settings;
use notch::settings::pages::Page;
use notch::shelf::payload::{Feedback, Offer, Payload};
use notch::shelf::targets::Action;
use notch::strings::Lang;
use notch::ui::Id;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, LPARAM, WPARAM};
use windows::Win32::UI::Input::{GetRegisteredRawInputDevices, RAWINPUTDEVICE};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const FULL_HD: PxRect = PxRect::new(0, 0, 1920, 1080);
/// Places on a full HD monitor without scaling.
pub const ON_EDGE: PxPoint = PxPoint::new(960, 0);
/// On the open panel, beside everything that can be pressed.
pub const ON_PANEL: PxPoint = PxPoint::new(962, 2);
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

/// Windows as the tests have it, whatever the PC they run on is set to.
pub fn look() -> Look {
    Look {
        lang: Lang::Nl,
        contrast: None,
        text_scale: 1.0,
        caret_blink: None,
        zone: "UTC".to_owned(),
        order: DateOrder::DayMonthYear,
    }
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

/// Draws as the app does, and can lose what it draws with.
struct Breakable {
    works: GlassPresenter,
    broken: Rc<Cell<bool>>,
    chooser: Rc<Chooser>,
    painted: Rc<RefCell<Vec<Surface>>>,
}

impl Presenter for Breakable {
    fn present(
        &mut self,
        window: WindowId,
        frame: &Frame,
        content: &mut Drawing<'_>,
    ) -> Result<()> {
        if self.broken.get() {
            return Err(D2DERR_RECREATE_TARGET.into());
        }
        let mut content = |canvas: &Canvas<'_>, fresh: bool| {
            let done = content(canvas, fresh);
            self.painted.borrow_mut().push(self.chooser.look());
            done
        };
        self.works.present(window, frame, &mut content)
    }

    fn release(&mut self) {
        self.works.release();
    }
}

/// The folder of a test, gone when the test is.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        // Most tests write nothing, and then there is no folder.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Nine in the morning on Wednesday 4 March 2026, in UTC.
pub const NINE: u64 = 1_772_614_800_000;
/// Long enough for a thread to get its turn on a busy machine; a test
/// that passes never waits this long.
const PATIENCE: Duration = Duration::from_secs(60);

/// The app on a full HD monitor, with nothing showing.
pub struct App {
    pub running: Running,
    pub profile: Profile,
    pub desk: Rc<ScriptedDesk>,
    pub clock: Rc<ManualClock>,
    pub heard: Rc<Recorder>,
    pub taken: Rc<Taken>,
    /// Set while nothing can be drawn.
    pub broken: Rc<Cell<bool>>,
    /// What the panel can know of this PC. Nothing, so it is solid, until
    /// a test says otherwise and has Windows announce it.
    pub facts: Rc<Cell<Facts>>,
    /// Set while there can be no blur behind the panel.
    pub no_blur: Rc<Cell<bool>>,
    /// How the panel looked each time its content was drawn.
    pub painted: Rc<RefCell<Vec<Surface>>>,
    _folder: Folder,
}

impl App {
    /// The app with something on the panel and behind its drops that only
    /// writes down what it hears. Only ever call this on a desktop of the
    /// test harness.
    pub fn start(test: &str) -> Self {
        let app = Self::build(test, true);
        app.running.panel().connect(app.heard.clone());
        app
    }

    /// The app as the user has it, with the pages on the panel. Only ever
    /// call this on a desktop of the test harness.
    pub fn with_pages(test: &str) -> Self {
        Self::build(test, false)
    }

    /// The same on a PC where it has never run: the first run is due.
    pub fn first_time(test: &str) -> Self {
        Self::build_with(test, false, Settings::default())
    }

    fn build(test: &str, takes_drops: bool) -> Self {
        let mut settings = Settings::default();
        settings.general.first_run_done = true;
        Self::build_with(test, takes_drops, settings)
    }

    fn build_with(test: &str, takes_drops: bool, settings: Settings) -> Self {
        let profile = profile(test);
        let desk = Rc::new(ScriptedDesk::with(Monitor {
            bounds: FULL_HD,
            work: FULL_HD,
            dpi: 96,
        }));
        let clock = Rc::new(ManualClock::default());
        clock.set_wall_ms(NINE);
        let broken = Rc::new(Cell::new(false));
        let taken = Rc::new(Taken::default());
        let facts = Rc::new(Cell::new(Facts::UNKNOWN));
        let (no_blur, painted) = (Rc::default(), Rc::default());
        let known = facts.clone();
        let mut glass = Glass::by(move || known.get()).unwrap();
        let chooser = glass.chooser.clone();
        glass.presenter = Box::new(Breakable {
            works: GlassPresenter::pretending(chooser.clone(), Rc::clone(&no_blur)).unwrap(),
            broken: broken.clone(),
            chooser,
            painted: Rc::clone(&painted),
        });
        let parts = Parts {
            desk: desk.clone(),
            clock: clock.clone(),
            glass,
            look: Box::new(look),
            drops: takes_drops.then(|| taken.clone() as Rc<dyn Drops>),
        };
        let running = Running::start(&profile, &settings, parts).unwrap();
        Self {
            _folder: Folder(profile.data_dir().to_owned()),
            running,
            profile,
            desk,
            clock,
            heard: Rc::default(),
            taken,
            broken,
            facts,
            no_blur,
            painted,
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

    /// Lets the workers of the app do their work until `done`.
    pub fn until(&self, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < PATIENCE, "waited for too long");
            assert_eq!(window::pump(), None);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn stage(&self) -> &Stage {
        self.running.stage()
    }

    /// What the host shows and what it is lent.
    pub fn look<T>(&self, look: impl FnOnce(&Host, &Context<'_>) -> T) -> T {
        self.stage().look_at(look).unwrap()
    }

    /// Opens the panel on this page with the pointer on it, and waits
    /// until it stands still.
    pub fn open(&self, page: Page) {
        self.running.panel().open_page(page);
        self.point_at(ON_PANEL);
        self.pass(SETTLE_MS);
        assert_eq!(self.state(), State::Open);
    }

    /// The pointer goes elsewhere, and the panel with it.
    pub fn leave(&self) {
        self.point_at(FAR_AWAY);
        self.pass(5_000);
        assert_eq!(self.state(), State::Hidden);
        assert!(!window::is_visible(self.panel_window()));
    }

    /// The user puts the panel away, which it is at once.
    pub fn put_away(&self) {
        self.deliver(message::HOTKEY, Shortcut::Toggle.id() as usize, 0);
        self.pass(SETTLE_MS);
        assert!(!window::is_visible(self.panel_window()));
    }

    /// Clicks in the middle of an element, as it was last drawn.
    pub fn click(&self, id: Id) {
        let rect = self.look(|host, _| host.kit().frame().get(id).unwrap().rect);
        let scale = self.running.panel().placement().unwrap().scale;
        let pixel = |dips: f32| (dips * scale) as i32;
        let at = PxPoint::new(
            pixel(rect.left() + rect.width() / 2.0),
            pixel(rect.top() + rect.height() / 2.0),
        );
        for event in [
            PointerEvent::Moved,
            PointerEvent::Pressed(Button::Primary),
            PointerEvent::Released(Button::Primary),
        ] {
            window::send(self.panel_window(), Message::Pointer(event, at));
        }
    }

    /// Whether the element was in the last frame.
    pub fn shows(&self, id: Id) -> bool {
        self.look(|host, _| host.kit().frame().get(id).is_some())
    }

    pub fn frames(&self) -> u32 {
        self.running.panel().frame_stats().frames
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
