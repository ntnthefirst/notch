//! What the smart layer shows and offers in the world of the scenes.

use super::World;
use crate::ai::Tool;
use crate::pages::{ForApp, Notice};
use crate::smart::context::Offer;
use crate::smart::restraint::{DownloadAction, download_actions};

/// What stands on the small notch.
#[derive(Clone)]
pub(super) enum Noticed {
    Question(Option<Tool>),
    Download(String, &'static [DownloadAction]),
    Nudge,
    Offers,
}

/// What fits the app in front.
#[derive(Clone)]
pub(super) struct Fitting {
    name: &'static str,
    offers: &'static [Offer],
    files: usize,
}

impl World {
    /// A tool asks something and waits.
    #[must_use]
    pub fn asked_by(mut self, tool: Option<Tool>) -> Self {
        self.noticed = Some(Noticed::Question(tool));
        self
    }

    /// A download with this name has finished.
    #[must_use]
    pub fn with_download(mut self, name: &str, convertible: bool) -> Self {
        let actions = download_actions(convertible);
        self.noticed = Some(Noticed::Download(name.to_owned(), actions));
        self
    }

    /// The nudge of a focus session.
    #[must_use]
    pub fn with_nudge_on_the_notch(mut self) -> Self {
        self.noticed = Some(Noticed::Nudge);
        self
    }

    /// This app is in front, with `files` selected in it.
    #[must_use]
    pub fn in_front(mut self, name: &'static str, offers: &'static [Offer], files: usize) -> Self {
        self.fitting = Some(Fitting {
            name,
            offers,
            files,
        });
        self
    }

    /// What fits that app stands on the small notch too.
    #[must_use]
    pub fn offered_on_the_notch(mut self) -> Self {
        self.noticed = Some(Noticed::Offers);
        self
    }

    pub(super) fn offers(&self) -> Option<ForApp<'_>> {
        self.fitting.as_ref().map(|app| ForApp {
            name: app.name,
            offers: app.offers,
            files: app.files,
        })
    }

    pub(super) fn smart_notice(&self) -> Option<Notice<'_>> {
        Some(match self.noticed.as_ref()? {
            Noticed::Question(tool) => Notice::Question { tool: *tool },
            Noticed::Download(name, actions) => Notice::Download { name, actions },
            Noticed::Nudge => Notice::Nudge,
            Noticed::Offers => Notice::Offers(self.offers()?),
        })
    }
}
