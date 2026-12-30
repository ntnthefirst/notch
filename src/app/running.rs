//! Everything that lives while the panel runs, tied together: the panel,
//! the service window, the tray icon, the global shortcuts, the watch for
//! full-screen, the requests of the helper processes and the drags from
//! other programs.
//!
//! All of it lives on one thread, the one that handles the messages. The
//! parts do not know each other. What one of them reports is passed on
//! here to the part it concerns.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::requests::Requests;
use crate::ai::hub::Hub;
use crate::fullscreen::{self, Change, Watcher};
use crate::geometry::Point;
use crate::hotkeys::{Action, GlobalShortcuts};
use crate::panel::clock::{Clock, SystemClock};
use crate::panel::desk::{Desk, SystemDesk};
use crate::panel::presenter::{LayeredPresenter, Presenter};
use crate::panel::{self, Drops, Observer, Panel};
use crate::platform::locale;
use crate::platform::service_window::{ServiceWindow, Subscription, message};
use crate::platform::window::{self, WindowId};
use crate::ports::Ports;
use crate::profile::Profile;
use crate::render::Result;
use crate::reveal::State;
use crate::settings::Settings;
use crate::settings::pages::Page;
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::shelf::targets;
use crate::strings::Lang;
use crate::tray::{Command, TrayIcon};

/// What differs between the app as the user runs it and a test of it.
pub struct Parts {
    pub desk: Rc<dyn Desk>,
    pub clock: Rc<dyn Clock>,
    pub presenter: Box<dyn Presenter>,
    /// Where files and text go that are dropped on the panel.
    pub drops: Rc<dyn Drops>,
}

impl Parts {
    /// The real desktop and the real time. Nothing takes a drop yet.
    pub fn system() -> Result<Self> {
        Ok(Self {
            desk: Rc::new(SystemDesk),
            clock: Rc::new(SystemClock::start()),
            presenter: Box::new(LayeredPresenter::new()?),
            drops: Rc::new(Nowhere),
        })
    }
}

/// No page takes what is dropped yet. The pointer shows that a drop does
/// nothing, so none arrives. The drag still brings the panel out. Files
/// from the menu of Explorer are turned down, so that nothing says they
/// were taken.
struct Nowhere;

impl Drops for Nowhere {
    fn hover(&self, _: &Offer, _: Point) -> Feedback {
        Feedback::None
    }

    fn left(&self) {}

    fn dropped(&self, _: Payload, _: Point) -> Feedback {
        Feedback::None
    }

    fn takes_files(&self) -> bool {
        false
    }

    fn handed(&self, _: targets::Action) {}
}

/// The running app. Dropping it lets go of everything, in the order of the
/// fields: what reports first, then what it reports to.
pub struct Running {
    _subscriptions: Vec<Subscription>,
    _shortcuts: GlobalShortcuts,
    _tray: Rc<TrayIcon>,
    _watcher: Rc<Watcher>,
    requests: Option<Requests>,
    hub: Rc<RefCell<Hub>>,
    panel: Rc<Panel>,
    // Last: the others unsubscribe from it and stop its timers on the way
    // out.
    _service: ServiceWindow,
    #[cfg(feature = "dev")]
    fakes: Option<crate::ports::Fakes>,
}

impl Running {
    /// Starts every part for `profile`. A test profile gets the fakes for
    /// everything that reaches outside the app. The thread that calls this
    /// has to handle its messages afterwards.
    pub fn start(profile: &Profile, settings: &Settings, parts: Parts) -> Result<Self> {
        let service = ServiceWindow::create(&ServiceWindow::class_for(profile.window_class()))?;
        let ports = Ports::for_profile(profile, service.handle());
        #[cfg(feature = "dev")]
        let fakes = ports.fakes.clone();
        let panel = Rc::new(Panel::create(
            profile.window_class(),
            panel::mode_of(settings),
            Rc::clone(&parts.desk),
            Rc::clone(&parts.clock),
            parts.presenter,
        )?);
        let watcher = Rc::new(watch(&service, ports.screen, &parts.desk, &panel));
        // The list of pages that show is never empty.
        let home = settings.pages.visible().first().copied();
        let home = home.unwrap_or(Page::Home);
        let tray = Rc::new(tray(&service, ports.tray, &panel, home));
        panel.observe(Rc::new(Around {
            watcher: Rc::downgrade(&watcher),
            tray: Rc::downgrade(&tray),
        }));
        tray.set_hidden(nothing_shows(panel.state()));
        let shortcuts = shortcuts(&service, ports.hotkeys, &panel);
        // Which shortcuts another program holds is for the settings to
        // show. The panel runs without them.
        let _ = shortcuts.apply(&settings.shortcuts);
        let hub = Rc::new(RefCell::new(Hub::new()));
        // Without the pipe the tools hear that Notch is not running. The
        // panel itself does not need it.
        let files = Rc::clone(&parts.drops);
        let requests = Requests::serve(profile, &service, Rc::clone(&hub), parts.clock, files).ok();
        // Without drags from other programs the panel is still a panel.
        let _ = panel.accept_drops(parts.drops);
        Ok(Self {
            _subscriptions: vec![
                on_close(&service, panel.id()),
                on_display_change(&service, &watcher, parts.desk),
            ],
            _shortcuts: shortcuts,
            _tray: tray,
            _watcher: watcher,
            requests,
            hub,
            panel,
            _service: service,
            #[cfg(feature = "dev")]
            fakes,
        })
    }

    pub fn panel(&self) -> &Panel {
        &self.panel
    }

    /// What the AI tools reported and asked.
    pub fn hub(&self) -> &Rc<RefCell<Hub>> {
        &self.hub
    }

    /// Whether helper processes can reach this app.
    pub fn takes_requests(&self) -> bool {
        self.requests.is_some()
    }

    /// The other ends of the fakes, when the profile is a test profile.
    #[cfg(feature = "dev")]
    pub fn fakes(&self) -> Option<&crate::ports::Fakes> {
        self.fakes.as_ref()
    }
}

/// Passes on what the panel says to the parts it concerns.
struct Around {
    watcher: Weak<Watcher>,
    tray: Weak<TrayIcon>,
}

impl Observer for Around {
    fn coming_out(&self) {
        // Windows does not announce every window that turns full-screen:
        // look again before the panel shows over one.
        if let Some(watcher) = self.watcher.upgrade() {
            watcher.refresh();
        }
    }

    fn state(&self, state: State) {
        if let Some(tray) = self.tray.upgrade() {
            tray.set_hidden(nothing_shows(state));
        }
    }
}

/// Whether the tray icon says that the panel is hidden. It does whenever
/// nothing shows, whatever the reason: that is when the entry of its menu
/// for hiding the panel would bring the notch out instead.
fn nothing_shows(state: State) -> bool {
    !matches!(state, State::Small | State::Open)
}

/// The monitor of the panel as the full-screen watch wants it. Empty when
/// there is none, which nothing can fill.
fn monitor_of(desk: &dyn Desk) -> fullscreen::Rect {
    desk.monitor()
        .map_or_else(fullscreen::Rect::default, |monitor| {
            let bounds = monitor.bounds;
            fullscreen::Rect::new(bounds.left, bounds.top, bounds.right, bounds.bottom)
        })
}

fn watch(
    service: &ServiceWindow,
    screen: Box<dyn fullscreen::Screen>,
    desk: &Rc<dyn Desk>,
    panel: &Rc<Panel>,
) -> Watcher {
    let shown = Rc::downgrade(panel);
    let watcher = Watcher::attach(service, screen, monitor_of(&**desk), move |change| {
        if let Some(panel) = shown.upgrade() {
            panel.full_screen(matches!(change, Change::Started(_)));
        }
    });
    if watcher.is_full_screen() {
        panel.full_screen(true);
    }
    watcher
}

fn tray(
    service: &ServiceWindow,
    port: Box<dyn crate::tray::Tray>,
    panel: &Rc<Panel>,
    home: Page,
) -> TrayIcon {
    let shown = Rc::downgrade(panel);
    let lang = Lang::from_tags(&locale::preferred_ui_languages());
    TrayIcon::attach(service, port, lang, move |command| {
        let Some(panel) = shown.upgrade() else {
            return;
        };
        match command {
            // The settings have no view of their own yet: the panel is
            // where they will be.
            Command::Open | Command::Settings => panel.open_page(home),
            Command::Toggle => panel.toggle(),
            Command::Quit => ask_to_close(panel.id()),
        }
    })
}

fn shortcuts(
    service: &ServiceWindow,
    port: Box<dyn crate::hotkeys::Hotkeys>,
    panel: &Rc<Panel>,
) -> GlobalShortcuts {
    let shown = Rc::downgrade(panel);
    GlobalShortcuts::attach(service, port, move |action| {
        let Some(panel) = shown.upgrade() else {
            return;
        };
        match action {
            Action::Toggle => panel.toggle(),
            Action::OpenClipboard => panel.open_page(Page::Clipboard),
        }
    })
}

/// Ends the app the orderly way: the window of the panel closes, which
/// ends the message loop, and whoever started the app lets go of it.
fn ask_to_close(panel: WindowId) {
    // A window that is gone has ended the loop already.
    let _ = window::ask_to_close(panel);
}

/// Something asks the hidden window to close, as a tool that ends programs
/// does: the app takes that as a request to end.
fn on_close(service: &ServiceWindow, panel: WindowId) -> Subscription {
    service.subscribe(message::CLOSE, move |_| ask_to_close(panel))
}

/// The watch for full-screen compares windows with the monitor of the
/// panel, which may be another one or another size now.
fn on_display_change(
    service: &ServiceWindow,
    watcher: &Rc<Watcher>,
    desk: Rc<dyn Desk>,
) -> Subscription {
    let watcher = Rc::downgrade(watcher);
    service.subscribe(message::DISPLAY_CHANGE, move |_| {
        if let Some(watcher) = watcher.upgrade() {
            watcher.set_panel_monitor(monitor_of(&*desk));
        }
    })
}
