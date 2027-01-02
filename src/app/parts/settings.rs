//! The window with the settings and the first run: opens and closes it,
//! lends it what there is, and carries out what it asks. Starting with
//! Windows and the menu of Explorer are changed here, and only for a
//! switch the user flips in the window.
//!
//! While the window is closed nothing is kept of it, and nothing runs.

mod carry;
mod mailbox;

use std::path::PathBuf;
use std::rc::Rc;
#[cfg(feature = "dev")]
use std::{cell::RefCell, rc::Weak};

use carry::NoCalendars;
use mailbox::Mailbox;

use super::ai::Ai;
use super::calendar::Calendar;
use super::mail::Mail;
use super::notifications::Notifications;
use super::smart::Smart;
use super::updates::Updates;
use super::{Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::calendar::{AccountEntry, JoinState};
use crate::app::updates::UpdateView;
use crate::autostart::{Autostart, RunKey};
use crate::clipboard::port::Port;
use crate::explorer_menu::{Classes, ExplorerMenu};
use crate::hotkeys::{Binding, GlobalShortcuts};
use crate::mail::account::Entry;
use crate::notifications::Access;
use crate::pages::ai::{Connected, ToolLink};
use crate::pages::{Models, Want};
use crate::panel::desk::Desk;
use crate::platform::app_name;
use crate::settings::shortcuts::{Shortcuts, registered};
use crate::settings::store;
use crate::settings_window::apply::{Backend, Book, Keys, Ports};
use crate::settings_window::{CalendarEntry, Section, SettingsEffect, SettingsWindow};
use crate::smart::counters::AppUsage;
use crate::storage::{DataDir, fingerprint};
use crate::strings::Text;

pub struct Tools {
    pub run_key: Box<dyn RunKey>,
    pub classes: Box<dyn Classes>,
    /// Read only for a paste into a field of the window.
    pub clipboard: Box<dyn Port>,
}

/// The shortcuts of the running app, for the window that changes them.
struct Registered(Rc<GlobalShortcuts>);

impl Keys for Registered {
    fn apply(&mut self, shortcuts: &Shortcuts) -> Vec<Binding> {
        self.0.apply(shortcuts)
    }
}

#[cfg(feature = "dev")]
thread_local! {
    static SHOWN: RefCell<Weak<SettingsWindow>> = const { RefCell::new(Weak::new()) };
}

/// The window the app of this thread has open, for a test that clicks
/// in it.
#[cfg(feature = "dev")]
pub fn shown() -> Option<Rc<SettingsWindow>> {
    SHOWN.with_borrow(Weak::upgrade)
}

/// What the window was last told, to tell it only news.
#[derive(Default, PartialEq)]
struct Seen {
    tools: Vec<ToolLink>,
    connection: Option<Connected>,
    said: Option<Text>,
    calendars: Vec<CalendarEntry>,
    mail: Vec<Entry>,
    accounts: Vec<AccountEntry>,
    joining: JoinState,
    habits: Vec<AppUsage>,
    waved_away: bool,
    updates: UpdateView,
    pinned: usize,
    access: Option<Access>,
}

pub struct Settings {
    mailbox: Rc<Mailbox>,
    /// `None` when Windows would not say which program this is: then there
    /// is nothing to start with Windows, and no window.
    backend: Option<Backend>,
    shortcuts: Rc<GlobalShortcuts>,
    class: String,
    desk: Rc<dyn Desk>,
    data: DataDir,
    window: Option<Rc<SettingsWindow>>,
    seen: Seen,
    /// Something changed that the window does not show yet.
    stale: bool,
    /// The window just opened: the links of the AI tools are looked up.
    look_up: bool,
    /// The screens of the first run are due.
    welcome: bool,
}

impl Settings {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let wake = start.wake(Name::Settings);
        let welcome = !start.settings.general.first_run_done;
        if welcome {
            // Shown once the app runs, not while it is being put together.
            wake();
        }
        let chooser = Rc::clone(start.chooser);
        let mailbox = Mailbox::new(chooser, tools.clipboard, wake);
        let root = start.data.root().to_string_lossy().into_owned();
        Self {
            mailbox: Rc::new(mailbox),
            backend: backend(tools.run_key, tools.classes, start),
            shortcuts: Rc::clone(start.shortcuts),
            // A profile of its own has a class of its own.
            class: format!("Notch.Settings.{:016x}", fingerprint(root.as_bytes())),
            desk: Rc::clone(start.desk),
            data: start.data.clone(),
            window: None,
            seen: Seen::default(),
            stale: false,
            look_up: false,
            welcome,
        }
    }

    /// Shows the window, on `section` when one is asked for. Returns
    /// whether there is one; the panel opens otherwise.
    pub fn show(&mut self, section: Option<Section>, with: &mut With<'_>) -> bool {
        let open = self.window.as_ref().filter(|window| window.is_open());
        if open.is_none() && !self.create(with) {
            return false;
        }
        if let Some(window) = &self.window {
            if let Some(section) = section {
                window.go(section);
            }
            window.show();
        }
        true
    }

    /// Makes the window, not yet shown.
    fn create(&mut self, with: &With<'_>) -> bool {
        let Some(backend) = &mut self.backend else {
            return false;
        };
        let bindings = self.shortcuts.apply(&registered(with.settings));
        backend.adopt(with.settings, bindings);
        *self.mailbox.model.borrow_mut() = backend.model(&NoCalendars, Vec::new(), &[]);
        // The one that was closed goes before there is another of its kind.
        self.window = None;
        self.mailbox.closed.set(false);
        let delegate = Rc::clone(&self.mailbox) as _;
        let first_run = !with.settings.general.first_run_done;
        let desk = Rc::clone(&self.desk);
        let data = self.data.clone();
        let Ok(window) = SettingsWindow::create(&self.class, delegate, desk, data, first_run)
        else {
            return false;
        };
        let window = Rc::new(window);
        #[cfg(feature = "dev")]
        SHOWN.set(Rc::downgrade(&window));
        self.window = Some(window);
        self.seen = Seen::default();
        self.stale = true;
        self.look_up = true;
        true
    }

    /// Carries out what the window asked and tells it what is new. Called
    /// after everything that happens, with the parts whose things the
    /// window shows.
    pub fn exchange(
        &mut self,
        ai: &mut Ai,
        calendar: &mut Calendar,
        smart: &mut Smart,
        mail: &mut Mail,
        (updates, notifications, pinned): (&mut Updates, &Notifications, usize),
        with: &mut With<'_>,
    ) {
        if self.window.is_none() && self.mailbox.is_empty() {
            return;
        }
        // Also what closing the window asks for: the first run counts as
        // seen.
        for effect in self.mailbox.take() {
            if let SettingsEffect::Update(act) = effect {
                updates.act(act, with);
                continue;
            }
            self.carry(effect, ai, calendar, smart, mail, with);
        }
        if self.mailbox.closed.get() {
            self.window = None;
            return;
        }
        if std::mem::take(&mut self.look_up) {
            look_up(ai, with);
            notifications.look(with);
        }
        let access = notifications.access();
        self.tell(ai, calendar, smart, mail, (updates, pinned, access), with);
    }

    fn tell(
        &mut self,
        ai: &Ai,
        calendar: &mut Calendar,
        smart: &Smart,
        mail: &Mail,
        (updates, pinned, access): (&Updates, usize, Option<Access>),
        with: &With<'_>,
    ) {
        let (Some(window), Some(backend)) = (&self.window, &self.backend) else {
            return;
        };
        let (tools, connection, said) = links(ai);
        let (entries, accounts, joining) = calendar.book().map_or_else(Default::default, |book| {
            (book.entries(), book.accounts(), book.joining())
        });
        let now = Seen {
            tools,
            connection,
            said,
            calendars: entries,
            accounts,
            joining,
            mail: mail.entries(),
            habits: smart.summary(with.now.wall.unix_ms),
            waved_away: smart.has_dismissals(),
            updates: updates.view(with),
            pinned,
            access,
        };
        if !self.stale && now == self.seen {
            return;
        }
        let book: &dyn Book = match calendar.book() {
            Some(book) => book,
            None => &NoCalendars,
        };
        let mut model = backend.model(book, now.habits.clone(), &now.tools);
        model.waved_away = now.waved_away;
        model.pinned = now.pinned;
        model.notification_access = now.access;
        model.connection.clone_from(&now.connection);
        model.mail.clone_from(&now.mail);
        model.updates.clone_from(&now.updates);
        let model_lang = model.lang();
        *self.mailbox.model.borrow_mut() = model;
        if now.said != self.seen.said {
            window.say(now.said.map(|said| said.get(model_lang).to_owned()));
        }
        if self.seen.joining == JoinState::Busy && now.joining == JoinState::Idle {
            window.account_added();
        }
        window.refresh();
        self.seen = now;
        self.stale = false;
    }
}

/// What the window's requests are carried out with.
fn backend(
    run_key: Box<dyn RunKey>,
    classes: Box<dyn Classes>,
    start: &Start<'_>,
) -> Option<Backend> {
    let exe = std::env::current_exe().ok()?;
    let ports = Ports {
        data: start.data.clone(),
        autostart: Autostart::new(run_key, &exe),
        menu: ExplorerMenu::new(classes, start.data.clone(), &exe),
        app_name: app_name::of,
        home: std::env::var_os("USERPROFILE").map(PathBuf::from),
        keys: Box::new(Registered(Rc::clone(start.shortcuts))),
    };
    // What this version does not know in the file stays in it.
    let mut document = store::load(&start.data).value;
    document.set(start.settings.clone());
    let mut backend = Backend::new(ports, document, start.windows_lang, Vec::new());
    backend.follow(start.look.regional);
    Some(backend)
}

/// Has the AI part look how the tools are linked, as it does when its page
/// comes on screen.
fn look_up(ai: &mut Ai, with: &mut With<'_>) {
    let wants = with.wants;
    with.wants = wants.with(Want::AiTools);
    ai.follow(with);
    with.wants = wants;
}

/// How the links stand, as the AI part lends it to its page.
fn links(ai: &Ai) -> (Vec<ToolLink>, Option<Connected>, Option<Text>) {
    let lent = ai.lend();
    let mut models = Models::default();
    lent.fill(&mut models);
    models.ai.map_or_else(Default::default, |view| {
        (view.tools.clone(), view.connection.clone(), view.said)
    })
}

impl Part for Settings {
    fn heard(&mut self, with: &mut With<'_>) {
        if std::mem::take(&mut self.welcome) {
            self.show(None, with);
        }
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        if let (Changed::Settings, Some(backend)) = (what, &mut self.backend) {
            let bindings = self.shortcuts.apply(&registered(with.settings));
            backend.adopt(with.settings, bindings);
        }
        if let (Changed::Windows, Some(backend)) = (what, &mut self.backend) {
            backend.follow(with.look.regional);
            let refused = backend.speak(with.windows_lang);
            if let (Some(window), Some(_)) = (&self.window, &refused) {
                window.say(refused);
            }
        }
        self.stale |= matches!(what, Changed::Settings | Changed::Windows);
    }

    /// Dropping the window keeps its place.
    fn close(&mut self) {
        self.window = None;
    }
}
