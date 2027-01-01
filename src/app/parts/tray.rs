//! The tray: kept files, conversions and sending to a phone. The app
//! behind it is [`TrayApp`].

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::{Ask, Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::tray::{Moment, Parts, TrayApp};
use crate::children::Children;
use crate::convert;
use crate::opener::Opener;
use crate::pages::{Models, TrayEffect, Want, Wants};
use crate::phone::sharing::Sharing;
use crate::platform::thumbnails::Thumbnails;
use crate::settings::Settings;
use crate::settings::pages::Page;
use crate::shelf::carry::DragEnd;
use crate::shelf::targets::Action;
use crate::smart::counters::Counters;
use crate::smart::document::OpenDocument;
use crate::smart::downloads::Downloads;

pub struct Tools {
    pub opener: Arc<dyn Opener>,
    pub children: Arc<dyn Children>,
    pub sharing: Box<dyn Sharing>,
    pub document: Arc<dyn OpenDocument>,
    /// Where files from a phone go.
    pub downloads: Arc<dyn Downloads>,
}

pub struct Tray {
    /// `None` once the app ends.
    app: Option<TrayApp>,
    /// The page is one the user wants, so files have somewhere to go.
    on: bool,
    /// What the app was told last about the pictures and the phone.
    wanted: (bool, bool, bool),
}

const fn moment(with: &With<'_>) -> Moment {
    Moment {
        ms: with.now.ms,
        unix_ms: with.now.wall.unix_ms,
    }
}

fn shows_page(settings: &Settings) -> bool {
    settings.pages.visible().contains(&Page::Tray)
}

impl Tray {
    /// Which format is used is counted in `counters`, with the other
    /// habits.
    pub fn connect(tools: Tools, counters: Rc<RefCell<Counters>>, start: &mut Start<'_>) -> Self {
        let parts = Parts {
            data: start.data.clone(),
            lang: start.look.lang,
            opener: tools.opener,
            children: tools.children,
            document: tools.document,
            sharing: tools.sharing,
            downloads: tools.downloads.folder(),
            thumbnails: Box::new(|wake| Thumbnails::start(move || wake())),
            abilities: convert::abilities,
            counters,
        };
        Self {
            app: Some(TrayApp::start(parts, start.wake(Name::Tray))),
            on: shows_page(start.settings),
            wanted: (false, false, false),
        }
    }

    pub fn carry_out(&mut self, effect: TrayEffect, with: &mut With<'_>) {
        if let Some(app) = &mut self.app {
            app.carry_out(effect, moment(with));
            with.redraw();
        }
    }

    /// Keeps, converts or sends files. Returns whether the panel is to open
    /// on the tray.
    pub fn take(&mut self, action: Action, with: &mut With<'_>) -> bool {
        let Some(app) = &mut self.app else {
            return false;
        };
        with.redraw();
        app.take(action)
    }

    /// Whether files have somewhere to go. Asked before they are taken.
    pub fn takes_files(&self) -> bool {
        self.on && self.app.is_some()
    }

    /// Files that were dragged out of the panel have landed, or not.
    pub fn dragged_out(&mut self, end: DragEnd, with: &mut With<'_>) {
        if let Some(app) = &mut self.app {
            app.dragged_out(end);
            with.redraw();
        }
    }
}

impl Part for Tray {
    fn heard(&mut self, with: &mut With<'_>) {
        let now = moment(with);
        let fresh = self.app.as_mut().is_some_and(|app| app.take_in(now));
        with.redraw_if(fresh);
        if self.app.as_mut().is_some_and(TrayApp::take_call_for_page) {
            with.ask(Ask::Open(Some(Page::Tray)));
        }
    }

    fn follow(&mut self, with: &mut With<'_>) {
        let (wants, now): (Wants, _) = (with.wants, moment(with));
        let wanted = (
            wants.has(Want::Thumbnails),
            wants.has(Want::Keepsakes),
            wants.has(Want::Sharing),
        );
        if let Some(app) = &mut self.app {
            app.set_wants(wants, now);
        }
        // Starting to share, or to show pictures, changes what the page
        // shows.
        with.redraw_if(std::mem::replace(&mut self.wanted, wanted) != wanted);
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        match (what, &mut self.app) {
            (Changed::Settings, _) => self.on = shows_page(with.settings),
            (Changed::Windows, Some(app)) => app.set_lang(with.lang()),
            _ => {}
        }
    }

    fn close(&mut self) {
        self.app = None;
    }
}

/// The tray of one frame.
pub struct Kept<'a>(Option<&'a TrayApp>);

impl Lend for Kept<'_> {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.tray = self.0.and_then(TrayApp::model);
    }
}

impl Lends for Tray {
    type Lent<'a> = Kept<'a>;

    fn lend(&self) -> Kept<'_> {
        Kept(self.app.as_ref())
    }
}
