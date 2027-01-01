//! What the app does for notifications: it reads them, asks for access on
//! a click, opens apps, and keeps what the user muted or hid.
//!
//! The run loop calls, all on the thread of the window:
//! - [`NotificationsApp::new`] once, with a `wake` that posts a message to
//!   that thread, then [`NotificationsApp::apply_settings`] with the stored
//!   settings, and again when they change from outside;
//! - [`NotificationsApp::set_demand`] with `Shown` when the panel opens and
//!   `Hidden` when it closes;
//! - [`NotificationsApp::take`] when the posted message arrives; it returns
//!   what is new, for whoever announces it;
//! - [`NotificationsApp::effect`] with every effect of the pages, and then
//!   stores [`NotificationsApp::settings`] when it differs from what is
//!   stored;
//! - [`NotificationsApp::set_focus`] when a focus session starts or ends;
//! - [`NotificationsApp::prepare`] and then [`NotificationsApp::state`] to
//!   lend the pages `Models::notifications` before a frame.
//!
//! Nothing a notification said leaves memory, is logged or is put in a
//! `Debug` text.

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::appicons::{AppIcons, AppIdentity, Tile};
use crate::focus::HeldNotification;
use crate::notifications::inbox::Inbox;
use crate::notifications::{
    Access, Arrival, Center, Demand, Focus, ListenError, OpenError, Update, Watcher,
};
use crate::opener::Opener;
use crate::pages::Effect;
use crate::pages::notifications::{NotificationsEffect, NotificationsState, NotificationsTrouble};
use crate::settings::notifications::{MutedApp, MutedApps, Notifications};
use crate::theme::notifications::APP_TILE;

/// Called on another thread when there is something to take.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// News from another thread.
enum News {
    Read(Update),
    Answered(Access),
    /// What Windows says about access, looked up on the side.
    Found(Access),
    Opened(Option<OpenError>),
}

/// The models of notifications and what keeps them up to date.
pub struct NotificationsApp {
    center: Center,
    muted: Vec<MutedApp>,
    access: Option<Access>,
    /// Windows lets the app read, as of the last time it said.
    allowed: bool,
    /// A list came in since access was given.
    listed: bool,
    unread: Option<ListenError>,
    unopened: Option<OpenError>,
    tiles: Vec<(String, Tile)>,
    focus: Focus,
    demand: Demand,
    /// The next list is what arrived while nothing looked, before the
    /// session that now holds: none of it is held back.
    settling: bool,
    watcher: Option<Watcher>,
    news: (Sender<News>, Receiver<News>),
    wake: Wake,
}

impl NotificationsApp {
    pub fn new(wake: Wake) -> Self {
        Self {
            center: Center::new(),
            muted: Vec::new(),
            access: None,
            allowed: false,
            listed: false,
            unread: None,
            unopened: None,
            tiles: Vec::new(),
            focus: Focus::Off,
            demand: Demand::Off,
            settling: false,
            watcher: None,
            news: mpsc::channel(),
            wake,
        }
    }

    /// Takes over what the user chose.
    pub fn apply_settings(&mut self, settings: &Notifications) {
        for app in &self.muted {
            self.center.set_muted(&app.key, false);
        }
        self.muted.clear();
        for app in &settings.muted.0 {
            if self.center.set_muted(&app.key, true) {
                self.muted.push(app.clone());
            }
        }
        self.center.set_hide_content(settings.hide_content);
        self.refresh();
    }

    /// What the user chose, to be stored.
    pub fn settings(&self) -> Notifications {
        Notifications {
            hide_content: self.center.hides_content(),
            muted: MutedApps(self.muted.clone()),
        }
    }

    /// Says how closely the notifications are followed. Never asks the
    /// user for anything.
    pub fn set_demand(&mut self, inbox: &dyn Inbox, demand: Demand) {
        self.demand = demand;
        if let Some(watcher) = &self.watcher {
            watcher.set_demand(demand);
        } else if demand != Demand::Off {
            let (news, wake) = (self.news.0.clone(), Arc::clone(&self.wake));
            let on_update = move |update| send(&news, &wake, News::Read(update));
            match inbox.watch(demand, Box::new(on_update)) {
                Ok(watcher) => self.watcher = Some(watcher),
                Err(error) => self.unread = Some(error),
            }
        }
    }

    fn refresh(&self) {
        if let Some(watcher) = &self.watcher {
            watcher.refresh();
        }
    }

    /// Asks Windows whether reading is allowed, to know whether the page
    /// has a use. Nothing is read and the user is asked nothing.
    pub fn look_up_access(&self, inbox: &dyn Inbox) {
        let (news, wake) = (self.news.0.clone(), Arc::clone(&self.wake));
        let on_answer = move |access| send(&news, &wake, News::Found(access));
        // A Windows that cannot say counts as a no.
        let _ = inbox.look_up_access(Box::new(on_answer));
    }

    pub const fn may_read(&self) -> bool {
        self.allowed
    }

    /// Takes in what came in. Returns the new notifications.
    pub fn take(&mut self) -> Vec<Arrival> {
        let mut arrivals = Vec::new();
        while let Ok(news) = self.news.1.try_recv() {
            match news {
                News::Read(Update::Access(access)) => self.answered(access),
                News::Read(Update::Notifications(list)) => {
                    self.listed = true;
                    self.unread = None;
                    let settling = std::mem::take(&mut self.settling);
                    let focus = if settling { Focus::Off } else { self.focus };
                    arrivals.extend(self.center.sync(list, focus));
                }
                News::Read(Update::Failed(error)) => self.unread = Some(error),
                News::Answered(access) => {
                    self.answered(access);
                    self.refresh();
                }
                News::Found(access) => self.allowed = access == Access::Allowed,
                News::Opened(failure) => self.unopened = failure,
            }
        }
        arrivals
    }

    fn answered(&mut self, access: Access) {
        self.access = Some(access);
        self.allowed = access == Access::Allowed;
        self.unread = None;
        // What may no longer be read is not kept either.
        if access != Access::Allowed {
            self.listed = false;
            self.center.sync(Vec::new(), self.focus);
        }
    }

    /// Carries out an effect of the notifications page. Returns whether it
    /// was one.
    pub fn effect(&mut self, effect: &Effect, inbox: &dyn Inbox, opener: &Arc<dyn Opener>) -> bool {
        let Effect::Notifications(effect) = effect else {
            return false;
        };
        self.unopened = None;
        match effect {
            NotificationsEffect::Ask => self.ask(inbox),
            NotificationsEffect::Open(app) => self.open(app.clone(), Arc::clone(opener)),
            NotificationsEffect::Mute { app, muted: true } => self.mute(app),
            NotificationsEffect::Mute { app, muted: false } => {
                self.center.set_muted(app, false);
                self.muted.retain(|muted| muted.key != *app);
                self.refresh();
            }
            NotificationsEffect::Clear(app) => {
                self.center.dismiss_app(app);
            }
            NotificationsEffect::HideContent(hide) => {
                self.center.set_hide_content(*hide);
                self.refresh();
            }
        }
        true
    }

    fn ask(&mut self, inbox: &dyn Inbox) {
        let (news, wake) = (self.news.0.clone(), Arc::clone(&self.wake));
        let on_answer = move |access| send(&news, &wake, News::Answered(access));
        self.unread = inbox.request_access(Box::new(on_answer)).err();
        if self.watcher.is_none() {
            self.set_demand(inbox, Demand::Shown);
        }
    }

    /// Opening can take a second, so a thread of its own does it.
    fn open(&mut self, app: String, opener: Arc<dyn Opener>) {
        let (news, wake) = (self.news.0.clone(), Arc::clone(&self.wake));
        let worker = thread::Builder::new().name("open-app".to_owned());
        let spawned = worker.spawn(move || {
            let failure = opener.app(&app).err().map(|not| not.reason);
            send(&news, &wake, News::Opened(failure));
        });
        if let Err(error) = spawned {
            self.unopened = Some(OpenError::Failed(error.raw_os_error().unwrap_or(0)));
        }
    }

    fn mute(&mut self, app: &str) {
        let name = self
            .center
            .groups()
            .iter()
            .find_map(|group| (group.key == app).then(|| group.app_name.to_owned()));
        if let Some(name) = name {
            if self.center.set_muted(app, true) {
                let key = app.to_owned();
                self.muted.push(MutedApp { key, name });
            }
        }
    }

    /// Holds what arrives while a focus session runs.
    pub fn set_focus(&mut self, focus: Focus) {
        if focus == Focus::Off {
            self.release(&[]);
        } else {
            self.settling |= self.focus == Focus::Off && self.demand == Demand::Off;
            self.focus = focus;
        }
    }

    /// Ends the holding, with what the session hands back in the order the
    /// notifications arrived.
    pub fn release(&mut self, handed_back: &[HeldNotification]) {
        self.focus = Focus::Off;
        self.settling = false;
        self.center.release(handed_back);
    }

    /// Whether the notifications are being followed, or could not be.
    pub fn is_started(&self) -> bool {
        self.watcher.is_some() || self.unread.is_some()
    }

    /// Looks up the tiles of the apps that are listed.
    pub fn prepare(&mut self, icons: &mut AppIcons, scale: f32) {
        self.tiles = self
            .center
            .groups()
            .iter()
            .map(|group| {
                let app = AppIdentity::AppId(group.app_id.to_owned());
                (group.key.to_owned(), icons.resolve(&app, APP_TILE, scale))
            })
            .collect();
    }

    pub fn state(&self) -> NotificationsState<'_> {
        let problem = self.access.and_then(Access::problem);
        let unread = self.unread.map(NotificationsTrouble::Read);
        let unopened = self.unopened.map(NotificationsTrouble::Open);
        NotificationsState {
            problem: problem.or(self.unread.filter(|_| self.center.count() == 0)),
            loading: self.watcher.is_some() && !self.listed,
            center: &self.center,
            tiles: &self.tiles,
            muted: &self.muted,
            trouble: unopened.or(unread),
        }
    }
}

fn send(news: &Sender<News>, wake: &Wake, message: News) {
    // Whoever no longer listens has nothing to be woken for.
    if news.send(message).is_ok() {
        wake();
    }
}
