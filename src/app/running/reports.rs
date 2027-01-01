//! Who hears what: the messages of the service window, and what the panel
//! and the settings report.

use std::rc::{Rc, Weak};

use super::{ask_to_close, monitor_of};
use crate::app::parts::Changed;
use crate::app::stage::Stage;
use crate::fullscreen::Watcher;
use crate::hotkeys::GlobalShortcuts;
use crate::look::Chooser;
use crate::panel::desk::Desk;
use crate::panel::{Observer, Panel};
use crate::platform::power;
use crate::platform::service_window::{ServiceWindow, Subscription, message, timer};
use crate::reveal::State;
use crate::settings::shortcuts::registered;
use crate::tray::TrayIcon;

/// Passes on what the panel says to those it concerns.
struct Around {
    watcher: Weak<Watcher>,
    tray: Weak<TrayIcon>,
    stage: Weak<Stage>,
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
        if let Some(stage) = self.stage.upgrade() {
            stage.follow();
        }
    }
}

/// Whether the tray icon says that the panel is hidden. It does whenever
/// nothing shows, whatever the reason: that is when the entry of its menu
/// for hiding the panel would bring the notch out instead.
fn nothing_shows(state: State) -> bool {
    !matches!(state, State::Small | State::Open)
}

pub(super) fn observe(
    panel: &Rc<Panel>,
    watcher: &Rc<Watcher>,
    tray: &Rc<TrayIcon>,
    stage: &Rc<Stage>,
) {
    let around = Around {
        watcher: Rc::downgrade(watcher),
        tray: Rc::downgrade(tray),
        stage: Rc::downgrade(stage),
    };
    around.state(panel.state());
    panel.observe(Rc::new(around));
}

/// Keeps the icon in the notification area in the language of the app.
pub(super) fn on_language(stage: &Rc<Stage>, tray: &Rc<TrayIcon>) {
    let tray = Rc::downgrade(tray);
    stage.on_language(Box::new(move |lang| {
        if let Some(tray) = tray.upgrade() {
            tray.set_language(lang);
        }
    }));
}

/// Has the menu of that icon say that there is a newer version.
pub(super) fn on_newer(stage: &Rc<Stage>, tray: &Rc<TrayIcon>) {
    let tray = Rc::downgrade(tray);
    stage.on_newer(Box::new(move |there_is| {
        if let Some(tray) = tray.upgrade() {
            tray.set_newer(there_is);
        }
    }));
}

/// Settings that a part changed and that are not about a page.
pub(super) fn on_settings(
    stage: &Rc<Stage>,
    panel: &Rc<Panel>,
    shortcuts: &Rc<GlobalShortcuts>,
    chooser: Rc<Chooser>,
) {
    let panel = Rc::downgrade(panel);
    let shortcuts = Rc::downgrade(shortcuts);
    stage.on_settings(Box::new(move |settings| {
        // Whatever changed, the panel is drawn again after this.
        let _ = chooser.set_setting(settings.appearance.surface);
        chooser.set_colours(settings.appearance.colours);
        if let Some(panel) = panel.upgrade() {
            panel.apply_settings(settings);
        }
        if let Some(shortcuts) = shortcuts.upgrade() {
            let _ = shortcuts.apply(&registered(settings));
        }
    }));
}

/// Something to do with the stage, for as long as it is there.
pub(super) fn with(stage: &Rc<Stage>, act: impl Fn(&Stage) + 'static) -> Box<dyn Fn()> {
    let stage = Rc::downgrade(stage);
    Box::new(move || {
        if let Some(stage) = stage.upgrade() {
            act(&stage);
        }
    })
}

pub(super) fn subscribe(
    service: &ServiceWindow,
    panel: &Panel,
    watcher: &Rc<Watcher>,
    stage: &Rc<Stage>,
    desk: Rc<dyn Desk>,
) -> Vec<Subscription> {
    let panel = panel.id();
    let watcher = Rc::downgrade(watcher);
    let on = |message, act: fn(&Stage, usize)| {
        let stage = Rc::downgrade(stage);
        service.subscribe(message, move |values| {
            if let Some(stage) = stage.upgrade() {
                act(&stage, values.wparam);
            }
        })
    };
    vec![
        // Something asks the hidden window to close, as a tool that ends
        // programs does: the app takes that as a request to end.
        service.subscribe(message::CLOSE, move |_| ask_to_close(panel)),
        // The watch for full-screen compares windows with the monitor of
        // the panel, which may be another one or another size now.
        service.subscribe(message::DISPLAY_CHANGE, move |_| {
            if let Some(watcher) = watcher.upgrade() {
                watcher.set_panel_monitor(monitor_of(&*desk));
            }
        }),
        on(message::PARTS, Stage::heard),
        on(message::TIMER, |stage, number| {
            if number == timer::PARTS {
                stage.tick();
            }
        }),
        on(message::SETTING_CHANGE, |stage, _| {
            stage.windows_changed(false);
        }),
        on(message::TIME_CHANGE, |stage, _| stage.windows_changed(true)),
        on(message::POWER, |stage, kind| {
            if power::is_awake(kind) {
                stage.tell(Changed::Awake);
            }
        }),
        // The process can be gone as soon as this is answered.
        on(message::END_SESSION, |stage, goes_on| {
            if goes_on != 0 {
                stage.close();
            }
        }),
    ]
}
