//! Everything that lives while the panel runs, tied together: the panel,
//! the service window, the tray icon, the global shortcuts, the watch for
//! full-screen, the requests of the helper processes, and the stage with
//! the pages and the parts of the app.
//!
//! All of it lives on one thread, the one that handles the messages. None
//! of these know each other. What one of them reports is passed on here to
//! those it concerns.

mod reports;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::look::Look;
use super::parts::glass::Glass;
use super::parts::tools;
use super::parts::{Changed, widgets};
use super::requests::{self, Requests};
use super::stage::{Build, ReadLook, Stage};
use crate::ai::hub::Hub;
use crate::fullscreen::{self, Change, Watcher};
use crate::hotkeys::{Action, GlobalShortcuts};
use crate::look::{Chooser, Facts, Watch};
use crate::panel::clock::{Clock, SystemClock};
use crate::panel::desk::{Desk, SystemDesk};
use crate::panel::presenter::Presenter;
use crate::panel::{self, Drops, Panel};
use crate::platform::service_window::{ServiceWindow, Subscription};
use crate::platform::timezone::SystemZones;
use crate::platform::window::{self, WindowId};
use crate::ports::Ports;
use crate::profile::Profile;
use crate::render::Result;
use crate::settings::Settings;
use crate::settings::pages::Page;
use crate::settings::shortcuts::registered;
use crate::settings_window::Section;
use crate::storage::DataDir;
use crate::strings::Lang;
use crate::tray::{Command, TrayIcon};

/// What differs between the app as the user runs it and a test of it.
pub struct Parts {
    pub desk: Rc<dyn Desk>,
    pub clock: Rc<dyn Clock>,
    /// What draws the panel.
    pub glass: Glass,
    /// Reads how Windows is set up, which a test makes up.
    pub look: ReadLook,
    /// Where files and text go that are dropped on the panel. The pages,
    /// when there is nothing here.
    pub drops: Option<Rc<dyn Drops>>,
}

impl Parts {
    /// The real desktop and the real time.
    pub fn system() -> Result<Self> {
        Ok(Self {
            desk: Rc::new(SystemDesk),
            clock: Rc::new(SystemClock::start()),
            glass: Glass::system()?,
            look: Box::new(Look::of_windows),
            drops: None,
        })
    }
}

/// The running app. Dropping it lets go of everything, in the order of the
/// fields: what reports first, then what it reports to.
pub struct Running {
    _subscriptions: Vec<Subscription>,
    /// Whether the panel can be glass.
    _surface: Watch,
    _shortcuts: Rc<GlobalShortcuts>,
    _tray: Rc<TrayIcon>,
    _watcher: Rc<Watcher>,
    requests: Option<Requests>,
    hub: Rc<RefCell<Hub>>,
    stage: Rc<Stage>,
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
        let (own, tools) = tools::hand_out(ports);
        let chooser = Rc::clone(&parts.glass.chooser);
        // Nothing was drawn yet, so nobody has to hear of it.
        let _ = chooser.set_setting(settings.appearance.surface);
        chooser.set_colours(settings.appearance.colours);
        let presenter = parts.glass.presenter;
        let panel = create_panel(profile, settings, &parts.desk, &parts.clock, presenter)?;
        let hub = Rc::new(RefCell::new(Hub::new()));
        let data = DataDir::new(profile.data_dir());
        let shortcuts = shortcuts(&service, own.hotkeys, &panel, settings);
        let stage = Rc::new(Stage::new(Build {
            service: &service,
            remote: panel.remote(),
            desk: Rc::clone(&parts.desk),
            clock: Rc::clone(&parts.clock),
            zones: Arc::new(SystemZones::new()),
            look: parts.look,
            chooser: Rc::clone(&chooser),
            data: data.clone(),
            settings: settings.clone(),
            hub: Rc::clone(&hub),
            shortcuts: &shortcuts,
            calls: own.calls,
            carry: own.carry,
            tools,
        })?);
        panel.connect(stage.clone());
        let surface = watch_surface(&service, &chooser, parts.glass.facts, &panel);
        let watcher = Rc::new(watch(&service, own.screen, &parts.desk, &panel));
        let tray = Rc::new(tray(&service, own.tray, &panel, &stage));
        // Before the parts are asked for the first time.
        reports::on_newer(&stage, &tray);
        reports::observe(&panel, &watcher, &tray, &stage);
        reports::on_language(&stage, &tray);
        reports::on_settings(&stage, &panel, &shortcuts, chooser);
        let drops = parts.drops.unwrap_or_else(|| stage.clone());
        let desk = helpers_desk(&hub, &data, &drops, parts.clock, &stage);
        // Without the pipe the tools hear that Notch is not running. The
        // panel itself does not need it.
        let requests = Requests::serve(profile, &service, desk).ok();
        // Without drags from other programs the panel is still a panel.
        let _ = panel.accept_drops(drops);
        Ok(Self {
            _subscriptions: reports::subscribe(&service, &panel, &watcher, &stage, parts.desk),
            _surface: surface,
            _shortcuts: shortcuts,
            _tray: tray,
            _watcher: watcher,
            requests,
            hub,
            stage,
            panel,
            _service: service,
            #[cfg(feature = "dev")]
            fakes,
        })
    }

    pub fn panel(&self) -> &Panel {
        &self.panel
    }

    /// What stands on the panel, with the parts of the app.
    pub fn stage(&self) -> &Rc<Stage> {
        &self.stage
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

impl Drop for Running {
    fn drop(&mut self) {
        // While everything it could still need is there.
        self.stage.close();
    }
}

/// The panel, not yet shown.
fn create_panel(
    profile: &Profile,
    settings: &Settings,
    desk: &Rc<dyn Desk>,
    clock: &Rc<dyn Clock>,
    presenter: Box<dyn Presenter>,
) -> Result<Rc<Panel>> {
    let panel = Panel::create(
        profile.window_class(),
        panel::mode_of(settings),
        Rc::clone(desk),
        Rc::clone(clock),
        presenter,
    )?;
    Ok(Rc::new(panel))
}

/// What a helper process can reach of the app.
fn helpers_desk(
    hub: &Rc<RefCell<Hub>>,
    data: &DataDir,
    files: &Rc<dyn Drops>,
    clock: Rc<dyn Clock>,
    stage: &Rc<Stage>,
) -> requests::Desk {
    requests::Desk {
        hub: Rc::clone(hub),
        widgets: widgets::host(data),
        files: Rc::clone(files),
        clock,
        answered: reports::with(stage, |stage| stage.tell(Changed::Answered)),
    }
}

/// Draws the panel again when whether it can be glass changes.
fn watch_surface(
    service: &ServiceWindow,
    chooser: &Rc<Chooser>,
    facts: Box<dyn Fn() -> Facts>,
    panel: &Panel,
) -> Watch {
    let remote = panel.remote();
    let repaint = move || remote.redraw();
    Watch::start(service, Rc::clone(chooser), facts, repaint)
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
    stage: &Rc<Stage>,
) -> TrayIcon {
    let shown = Rc::downgrade(panel);
    let stage = Rc::downgrade(stage);
    let lang = stage.upgrade().map_or(Lang::En, |stage| stage.lang());
    TrayIcon::attach(service, port, lang, move |command| {
        let Some(panel) = shown.upgrade() else {
            return;
        };
        let Some(stage) = stage.upgrade() else {
            return;
        };
        let show_settings = |section| {
            if !stage.show_settings(section) {
                panel.remote().open();
            }
        };
        match command {
            // No page is asked for: the panel picks its own.
            Command::Open => panel.remote().open(),
            Command::Settings => show_settings(None),
            Command::Update => show_settings(Some(Section::About)),
            Command::Toggle => panel.toggle(),
            Command::Quit => ask_to_close(panel.id()),
        }
    })
}

fn shortcuts(
    service: &ServiceWindow,
    port: Box<dyn crate::hotkeys::Hotkeys>,
    panel: &Rc<Panel>,
    settings: &Settings,
) -> Rc<GlobalShortcuts> {
    let shown = Rc::downgrade(panel);
    let shortcuts = GlobalShortcuts::attach(service, port, move |action| {
        let Some(panel) = shown.upgrade() else {
            return;
        };
        match action {
            Action::Toggle => panel.toggle(),
            Action::OpenClipboard => panel.open_page(Page::Clipboard),
        }
    });
    // Which shortcuts another program holds is for the settings to show.
    // The panel runs without them.
    let _ = shortcuts.apply(&registered(settings));
    Rc::new(shortcuts)
}

/// Ends the app the orderly way: the window of the panel closes, which
/// ends the message loop, and whoever started the app lets go of it.
fn ask_to_close(panel: WindowId) {
    // A window that is gone has ended the loop already.
    let _ = window::ask_to_close(panel);
}
