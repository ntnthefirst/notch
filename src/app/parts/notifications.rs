//! The notifications of other apps. The app behind it is
//! [`NotificationsApp`](crate::app::notifications::NotificationsApp).
//!
//! They are read while their page is on screen and while a focus session
//! holds them back. Each time the panel opens they are also looked at once,
//! only to see whether there is one. Out of sight nothing is read.

use std::sync::Arc;

use super::{Ask, Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::notifications::NotificationsApp;
use crate::appicons::AppIcons;
use crate::appicons::system::MakeFetch;
use crate::focus::HeldNotification;
use crate::notifications::inbox::Inbox;
use crate::notifications::{Access, Demand, Focus};
use crate::opener::Opener;
use crate::pages::{Effect, Models};
use crate::settings::pages::Page;

pub struct Tools {
    pub inbox: Box<dyn Inbox>,
    pub opener: Arc<dyn Opener>,
    pub icons: Arc<MakeFetch>,
}

pub struct Notifications {
    app: NotificationsApp,
    inbox: Box<dyn Inbox>,
    opener: Arc<dyn Opener>,
    icons: AppIcons,
    demand: Demand,
    /// The panel is open.
    open: bool,
    /// A focus session holds notifications back.
    holding: bool,
    /// Held arrivals the session has not been told of, oldest first.
    held: Vec<(String, u64)>,
}

impl Notifications {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let wake = start.wake(Name::Notifications);
        let mut app = NotificationsApp::new(Arc::clone(&wake));
        app.apply_settings(&start.settings.notifications);
        Self {
            app,
            inbox: tools.inbox,
            opener: tools.opener,
            icons: AppIcons::new(tools.icons, move || wake()),
            demand: Demand::Off,
            open: false,
            holding: false,
            held: Vec::new(),
        }
    }

    /// What only the notifications page asks for.
    pub fn carry_out(&mut self, effect: &Effect, with: &mut With<'_>) {
        if !self.app.effect(effect, &*self.inbox, &self.opener) {
            return;
        }
        let chosen = self.app.settings();
        if chosen != with.settings.notifications {
            with.ask(Ask::Settings(Box::new(move |settings| {
                settings.notifications = chosen;
            })));
        }
        self.prepare(with);
        with.redraw();
    }

    /// Finds out whether Notch may read them, for the window with the
    /// settings. The user is asked nothing, and while the page is off
    /// nothing is looked at.
    pub fn look(&self, with: &With<'_>) {
        if with.settings.pages.is_enabled(Page::Notifications) {
            self.app.look(&*self.inbox);
        }
    }

    pub fn access(&self) -> Option<Access> {
        self.app.access()
    }

    /// What arrived while a session holds, for the session to count.
    pub fn take_held(&mut self) -> Vec<(String, u64)> {
        std::mem::take(&mut self.held)
    }

    /// Follows the focus session: holds while there is one, and lets go of
    /// what it hands back at its end.
    pub fn hold_back(&mut self, holding: bool, released: &[HeldNotification], with: &mut With<'_>) {
        if holding == self.holding {
            return;
        }
        self.holding = holding;
        if holding {
            self.app.set_focus(Focus::On);
        } else {
            self.app.release(released);
            self.prepare(with);
            with.redraw();
        }
    }

    /// Reads as closely as what is on screen asks for.
    pub fn attend(&mut self, with: &mut With<'_>) {
        let looked_at = self.open && with.host.current() == Some(Page::Notifications);
        let demand = if !with.settings.pages.is_enabled(Page::Notifications) {
            Demand::Off
        } else if looked_at {
            Demand::Shown
        } else if self.holding {
            Demand::Hidden
        } else {
            Demand::Off
        };
        if demand != self.demand {
            self.demand = demand;
            self.app.set_demand(&*self.inbox, demand);
            self.prepare(with);
            with.redraw();
        }
    }

    fn prepare(&mut self, with: &With<'_>) {
        if self.open {
            self.app.prepare(&mut self.icons, with.scale());
        }
    }
}

impl Part for Notifications {
    fn heard(&mut self, with: &mut With<'_>) {
        for arrival in self.app.take() {
            if arrival.held {
                self.held.push((arrival.app_name, arrival.id));
            }
        }
        self.prepare(with);
        with.redraw();
    }

    fn opening(&mut self, with: &mut With<'_>) {
        self.open = true;
        // The answer comes later; the tab then joins the row.
        self.look(with);
        self.prepare(with);
    }

    fn hidden(&mut self, _: &mut With<'_>) {
        self.open = false;
        self.icons.release();
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        let chosen = &with.settings.notifications;
        if what == Changed::Settings && *chosen != self.app.settings() {
            self.app.apply_settings(chosen);
        }
    }
}

impl Lend for &NotificationsApp {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.notifications = self.is_started().then(|| self.state());
        models.has_notifications = self.has_any();
    }
}

impl Lends for Notifications {
    type Lent<'a> = &'a NotificationsApp;

    fn lend(&self) -> &NotificationsApp {
        &self.app
    }
}
