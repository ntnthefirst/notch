//! The mail. The app behind it is [`MailApp`].
//!
//! An account is connected while its page shows, and in the background
//! only when the user switched that on. Otherwise there is no connection
//! and no thread.

use std::sync::Arc;

use super::{Ask, Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::mail::MailApp;
use crate::mail::account::{Entry, NotAdded, Wish};
use crate::mail::port::Dial;
use crate::pages::{MailEffect, Models, Want};
use crate::settings::pages::Page;

pub struct Tools {
    pub dial: Arc<dyn Dial>,
}

pub struct Mail {
    /// `None` once the app ends.
    app: Option<MailApp>,
}

impl Mail {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let wake = start.wake(Name::Mail);
        Self {
            app: Some(MailApp::start(start.data.clone(), tools.dial, wake)),
        }
    }

    pub fn carry_out(&mut self, effect: MailEffect, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        if let Some(effect) = app.carry_out(effect, with.now.ms) {
            with.ask(Ask::Do(effect));
        }
        with.redraw();
    }

    /// The accounts, for the window with the settings.
    pub fn entries(&self) -> Vec<Entry> {
        self.app.as_ref().map(MailApp::entries).unwrap_or_default()
    }

    /// Adds or removes an account, which the user asked for there.
    pub fn wish(&mut self, wish: &Wish, with: &mut With<'_>) -> Result<(), NotAdded> {
        with.redraw();
        let app = self.app.as_mut().ok_or(NotAdded::NotKept)?;
        app.wish(wish, with.now.ms)
    }
}

impl Part for Mail {
    fn heard(&mut self, with: &mut With<'_>) {
        let now = with.now.ms;
        let fresh = self.app.as_mut().is_some_and(|app| app.take_in(now));
        with.redraw_if(fresh);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        let settings = with.settings;
        let on = settings.mail.background && settings.pages.is_enabled(Page::Mail);
        let wanted = with.wants.has(Want::Mail) || (on && !with.saving);
        let changed = app.set_wanted(wanted, with.now.ms);
        with.redraw_if(changed);
    }

    fn due(&self) -> Option<u64> {
        self.app.as_ref().and_then(MailApp::due)
    }

    fn tick(&mut self, with: &mut With<'_>) {
        let now = with.now.ms;
        let changed = self.app.as_mut().is_some_and(|app| app.tick(now));
        with.redraw_if(changed);
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        if let (Changed::Awake, Some(app)) = (what, &mut self.app) {
            app.awake(with.now.ms);
        }
    }

    /// Dropping the app ends every connection.
    fn close(&mut self) {
        self.app = None;
    }
}

/// The mail of one frame.
pub struct Received<'a>(Option<&'a MailApp>);

impl Lend for Received<'_> {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.mail = self.0.and_then(MailApp::model);
    }
}

impl Lends for Mail {
    type Lent<'a> = Received<'a>;

    fn lend(&self) -> Received<'_> {
        Received(self.app.as_ref())
    }
}
