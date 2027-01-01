//! Keeps the icon in the notification area and passes on what the user
//! does with it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::notify::{self, Gesture};
use super::{Anchor, Command, Look, Menu, Taskbar, Tray, tooltip};
use crate::platform::service_window::{
    Handle, Message, ServiceWindow, Subscription, message, taskbar_created, timer,
};
use crate::strings::Lang;
use crate::theme::tray::{RETRIES, RETRY_MS};

/// The tray icon of the app, there for as long as this value is. Dropping
/// it takes the icon away.
pub struct TrayIcon {
    core: Rc<Core>,
    _subscriptions: Vec<Subscription>,
}

impl TrayIcon {
    /// Puts the icon in the notification area and starts listening on the
    /// service window. `on_command` is called, on the thread of that
    /// window, for a click on the icon and for a choice from its menu.
    pub fn attach(
        window: &ServiceWindow,
        port: Box<dyn Tray>,
        lang: Lang,
        on_command: impl FnMut(Command) + 'static,
    ) -> Self {
        let core = Rc::new(Core {
            port: RefCell::new(port),
            window: window.handle(),
            on_command: RefCell::new(Box::new(on_command)),
            lang: Cell::new(lang),
            hidden: Cell::new(false),
            newer: Cell::new(false),
            taskbar: Cell::new(Taskbar::Dark),
            present: Cell::new(false),
            attempts_left: Cell::new(0),
            overdue: Cell::new(false),
            closed: Cell::new(false),
        });
        let listen = |message, handle: fn(&Core, Message)| {
            let core = Rc::clone(&core);
            window.subscribe(message, move |values| handle(&core, values))
        };
        let mut subscriptions = vec![
            listen(message::TRAY, Core::on_report),
            listen(message::TIMER, Core::on_timer),
            listen(message::SETTING_CHANGE, Core::on_setting_change),
        ];
        // Without the number of the broadcast the icon still works; it is
        // only not put back when Explorer restarts.
        if let Ok(new_taskbar) = taskbar_created() {
            subscriptions.push(listen(new_taskbar, Core::on_new_taskbar));
        }
        core.place_afresh();
        Self {
            core,
            _subscriptions: subscriptions,
        }
    }

    /// Tells the icon whether the panel is hidden, which changes its
    /// tooltip and its menu.
    pub fn set_hidden(&self, hidden: bool) {
        if self.core.hidden.replace(hidden) != hidden {
            self.core.refresh();
        }
    }

    /// Tells the icon whether there is a newer version of Notch, which
    /// only its menu says.
    pub fn set_newer(&self, newer: bool) {
        self.core.newer.set(newer);
    }

    /// Changes the language of the tooltip and the menu.
    pub fn set_language(&self, lang: Lang) {
        if self.core.lang.replace(lang) != lang {
            self.core.refresh();
        }
    }

    /// Whether the notification area has the icon, as far as the app
    /// knows.
    pub fn is_present(&self) -> bool {
        self.core.present.get()
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.core.closed.set(true);
        self.core.window.stop_timer(timer::TRAY_RETRY);
        // While the menu is open the notification area is in use; then
        // the icon goes as soon as the menu closes.
        if let Ok(mut port) = self.core.port.try_borrow_mut() {
            port.remove();
        }
    }
}

struct Core {
    port: RefCell<Box<dyn Tray>>,
    window: Handle,
    on_command: RefCell<Box<dyn FnMut(Command)>>,
    lang: Cell<Lang>,
    hidden: Cell<bool>,
    newer: Cell<bool>,
    /// The taskbar the icon was last drawn for.
    taskbar: Cell<Taskbar>,
    /// The notification area has the icon, as far as the app knows.
    present: Cell<bool>,
    /// How often adding the icon is still tried again.
    attempts_left: Cell<u32>,
    /// The icon has to be put back or brought up to date, which could not
    /// be done while the menu was open.
    overdue: Cell<bool>,
    /// The owner is gone; the icon must go too and not come back.
    closed: Cell<bool>,
}

impl Core {
    fn look(&self, port: &dyn Tray) -> Look {
        Look {
            taskbar: port.taskbar(),
            tooltip: tooltip(self.hidden.get(), self.lang.get()),
        }
    }

    /// Adds the icon, and keeps trying for a while when that fails.
    fn place_afresh(&self) {
        self.attempts_left.set(RETRIES);
        self.place();
    }

    fn place(&self) {
        if self.closed.get() {
            return;
        }
        let Ok(mut port) = self.port.try_borrow_mut() else {
            self.overdue.set(true);
            return;
        };
        let look = self.look(port.as_ref());
        let placed = port.add(&look).is_ok();
        drop(port);
        self.present.set(placed);
        self.taskbar.set(look.taskbar);
        if placed || self.attempts_left.get() == 0 {
            self.window.stop_timer(timer::TRAY_RETRY);
        } else if self
            .window
            .start_timer(timer::TRAY_RETRY, RETRY_MS)
            .is_err()
        {
            // No timer, so no later attempt: the next new taskbar is the
            // next chance.
            self.attempts_left.set(0);
        }
    }

    /// Brings the icon up to date with the state and the taskbar.
    fn refresh(&self) {
        // An icon that is not there yet gets the current look when it is
        // added.
        if self.closed.get() || !self.present.get() {
            return;
        }
        let Ok(mut port) = self.port.try_borrow_mut() else {
            self.overdue.set(true);
            return;
        };
        let look = self.look(port.as_ref());
        let updated = port.update(&look).is_ok();
        drop(port);
        self.taskbar.set(look.taskbar);
        if !updated {
            // The notification area lost the icon without saying so.
            self.place_afresh();
        }
    }

    fn on_report(&self, values: Message) {
        match notify::decode(values.wparam, values.lparam) {
            Some(Gesture::Activate) => self.emit(Command::Open),
            Some(Gesture::Menu(at)) => self.open_menu(at),
            None => {}
        }
    }

    fn open_menu(&self, at: Anchor) {
        let lang = self.lang.get();
        let mut menu = Menu::build(self.hidden.get(), lang);
        if self.newer.get() {
            menu = menu.with_newer(lang);
        }
        let picked = match self.port.try_borrow_mut() {
            Ok(mut port) => port.choose(&menu, at),
            Err(_) => return,
        };
        if self.closed.get() {
            if let Ok(mut port) = self.port.try_borrow_mut() {
                port.remove();
            }
            return;
        }
        if self.overdue.take() {
            // Adding an icon that is there brings it up to date.
            self.place_afresh();
        }
        if let Some(command) = picked {
            self.emit(command);
        }
    }

    fn on_new_taskbar(&self, _: Message) {
        // Explorer made a new taskbar, which has none of the old icons.
        self.present.set(false);
        self.place_afresh();
    }

    fn on_timer(&self, values: Message) {
        if values.wparam != timer::TRAY_RETRY {
            return;
        }
        let left = self.attempts_left.get();
        if self.present.get() || left == 0 {
            self.window.stop_timer(timer::TRAY_RETRY);
            return;
        }
        self.attempts_left.set(left - 1);
        self.place();
    }

    fn on_setting_change(&self, _: Message) {
        // Windows names no setting that can be relied on here, so the one
        // that matters is read again.
        let Ok(port) = self.port.try_borrow() else {
            self.overdue.set(true);
            return;
        };
        let taskbar = port.taskbar();
        drop(port);
        if taskbar != self.taskbar.get() {
            self.refresh();
        }
    }

    fn emit(&self, command: Command) {
        // A command that comes in while the app is still busy with the
        // last one is dropped instead of entering the app a second time.
        if let Ok(mut on_command) = self.on_command.try_borrow_mut() {
            on_command(command);
        }
    }
}
