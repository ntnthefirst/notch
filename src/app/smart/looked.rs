//! The app that was in front when the panel came, for as long as it is on
//! screen, and what the pages are lent of it.

use std::path::PathBuf;
use std::sync::Arc;

use super::front::{InFront, Selecting};
use crate::app::parts::Wake;
use crate::media::SessionId;
use crate::pages::ForApp;
use crate::settings::pages::Pages;
use crate::smart::context::Offer;
use crate::smart::front::{Front, WindowId};
use crate::theme::smart::CONTEXT_OFFER_MS;

/// What was seen, and what follows from it.
#[derive(Default)]
pub struct Looked {
    app: Option<InFront>,
    name: String,
    offers: Vec<Offer>,
    selecting: Selecting,
    /// When the user brought up the small notch, until what fits the app
    /// has been offered on it.
    came_ms: Option<u64>,
}

impl Looked {
    pub const fn app(&self) -> Option<&InFront> {
        self.app.as_ref()
    }

    /// The program that is in front.
    pub fn process(&self) -> Option<&str> {
        let app = self.app.as_ref()?;
        Some(&app.window.process)
    }

    /// Looks which app is in front. `came_ms` is now when the user has just
    /// brought up the small notch.
    pub fn look(&mut self, front: &Arc<dyn Front>, came_ms: Option<u64>, wake: &Wake) {
        self.came_ms = came_ms;
        let Some(window) = front.current() else {
            return;
        };
        if self.app.as_ref().is_some_and(|app| app.window == window) {
            return;
        }
        let app = InFront::new(window);
        self.name = app.name();
        self.offers.clear();
        if app.holds_files() {
            self.selecting.ask(front, app.window.window, wake);
        }
        self.app = Some(app);
    }

    /// Takes in which files are selected, once that is known. Returns
    /// whether it is news.
    pub fn take_selected(&mut self) -> bool {
        let Some((window, files)) = self.selecting.take() else {
            return false;
        };
        self.put_files(window, files);
        true
    }

    fn put_files(&mut self, window: WindowId, files: Vec<PathBuf>) {
        let app = self.app.as_mut();
        if let Some(app) = app.filter(|app| app.window.window == window) {
            app.files = files;
        }
    }

    /// What plays a video in it now.
    pub fn set_video(&mut self, video: Option<SessionId>) {
        if let Some(app) = &mut self.app {
            app.video = video;
        }
    }

    /// Works out what fits the app, without what was waved away too often.
    /// Returns whether that changed.
    pub fn weigh(&mut self, pages: &Pages, silenced: impl Fn(Offer, &str) -> bool) -> bool {
        let Some(app) = &self.app else {
            return false;
        };
        let mut offers = app.offers(pages);
        offers.retain(|offer| !silenced(*offer, &app.window.process));
        let changed = offers != self.offers;
        self.offers = offers;
        changed
    }

    /// Whether there is something to offer on the small notch. What only
    /// starts to fit later, as a video does, no longer goes with the user
    /// bringing it up.
    pub fn wants_room(&self, now_ms: u64) -> bool {
        let just_came = |came: u64| now_ms.saturating_sub(came) < CONTEXT_OFFER_MS;
        self.came_ms.is_some_and(just_came) && !self.offers.is_empty()
    }

    /// What to offer there and for which program, once.
    pub fn take_first(&mut self, now_ms: u64) -> Option<(Offer, &str)> {
        if !self.wants_room(now_ms) {
            return None;
        }
        self.came_ms = None;
        let first = *self.offers.first()?;
        Some((first, self.process()?))
    }

    /// Next time it is looked at anew.
    pub fn forget(&mut self) {
        self.app = None;
        self.offers.clear();
        self.came_ms = None;
    }

    pub fn lend(&self) -> Option<ForApp<'_>> {
        let app = self.app.as_ref().filter(|_| !self.offers.is_empty())?;
        Some(ForApp {
            name: &self.name,
            offers: &self.offers,
            files: app.files.len(),
        })
    }
}
