//! What the smart layer shows and offers: the one thing that stands on
//! the small notch without being asked for, and what fits the app in
//! front. And what the user answers to it.

use std::fmt;

use super::context::Context;
use super::page::PageId;
use crate::ai::Tool;
use crate::smart::context::Offer;
use crate::smart::restraint::DownloadAction;

/// What stands on the small notch for a moment, instead of what the
/// ranking picks.
#[derive(Clone, Copy)]
pub enum Notice<'a> {
    /// A tool asks something and waits. It is answered on its own page,
    /// never here.
    Question { tool: Option<Tool> },
    /// A download has finished.
    Download {
        name: &'a str,
        actions: &'a [DownloadAction],
    },
    /// A distracting app has had the user for a while during a focus
    /// session.
    Nudge,
    /// What fits the app the user works in: they brought the notch up.
    Offers(ForApp<'a>),
}

impl Notice<'_> {
    /// The page the panel opens on after a press beside the buttons.
    /// `None` for the page it would open on anyway.
    pub const fn page(&self) -> Option<PageId> {
        match self {
            Self::Question { .. } => Some(PageId::Ai),
            Self::Nudge => Some(PageId::Focus),
            Self::Download { .. } | Self::Offers(_) => None,
        }
    }
}

/// Without the name of the file, which is the user's.
impl fmt::Debug for Notice<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Question { tool } => write!(f, "Question({tool:?})"),
            Self::Download { actions, .. } => write!(f, "Download({actions:?})"),
            Self::Nudge => f.write_str("Nudge"),
            Self::Offers(offers) => offers.fmt(f),
        }
    }
}

/// What the notch can do for the app that was in front when the user
/// brought it up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForApp<'a> {
    /// What people call the app.
    pub name: &'a str,
    /// The most fitting first. Never empty.
    pub offers: &'a [Offer],
    /// How many files are selected in it.
    pub files: usize,
}

/// What the user answers. It is about what shows at that moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmartEffect {
    /// Do this with the download.
    Download(DownloadAction),
    /// Do this for the app in front.
    Offer(Offer),
    /// The user goes along with it: to the question, or back to work.
    Taken,
    /// Away with it. Three times in a row and it stays away.
    Dismiss,
}

/// Whether the microphone is muted already, so that the offer to mute it
/// is the offer to undo that.
pub fn is_muted(cx: &Context<'_>) -> bool {
    cx.models.calls.microphone == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_file_stays_out_of_debug_output() {
        let notice = Notice::Download {
            name: "geheim.pdf",
            actions: &[DownloadAction::Open],
        };
        assert_eq!(format!("{notice:?}"), "Download([Open])");
    }
}
