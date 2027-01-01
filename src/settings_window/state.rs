//! What the window remembers between frames that no setting holds: where
//! it is, what is typed and what is waiting for an answer.

use super::fields::Fields;
use super::sections::Section;
use crate::hotkeys::Action;
use crate::mail::account::{NotAdded, Provider};
use crate::ui::Scroll;

/// Something that is done only after a second click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pending {
    RemoveCalendar(u32),
    ClearClipboard,
    ResetHabits,
    /// A new key for the AI tools.
    NewKey,
    RemoveMail(u32),
}

/// The mail account that is about to be added.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MailForm {
    pub(super) provider: Provider,
    /// Why what was typed cannot be used.
    pub(super) problem: Option<NotAdded>,
}

/// No derived `Debug`: the fields hold what the user typed.
#[derive(Default)]
pub(super) struct State {
    pub(super) section: Section,
    pub(super) scroll: Scroll,
    pub(super) side: Scroll,
    pub(super) fields: Fields,
    /// The shortcut that waits for its keys, and why the last ones were
    /// not taken.
    pub(super) recording: Option<Action>,
    pub(super) refused: Option<String>,
    pub(super) pending: Option<Pending>,
    /// The calendar being changed, with the colour picked for it.
    pub(super) editing: Option<(u32, u8)>,
    /// The colour for a calendar that is about to be added.
    pub(super) colour: u8,
    pub(super) bad_link: bool,
    pub(super) mail: MailForm,
    /// Why the last thing asked for did not happen.
    pub(super) notice: Option<String>,
    /// The screen of the first run that shows, when it shows.
    pub(super) first_run: Option<u8>,
}

impl State {
    pub(super) fn record(&mut self, action: Option<Action>) {
        self.recording = action;
        self.refused = None;
    }

    /// Goes to a section, leaving behind what only made sense in the old
    /// one.
    pub(super) fn go(&mut self, section: Section) {
        if section == self.section {
            return;
        }
        self.section = section;
        self.scroll = Scroll::default();
        self.record(None);
        self.pending = None;
        self.editing = None;
        self.notice = None;
        self.bad_link = false;
        self.mail.problem = None;
        // No password waits in a section that is out of sight.
        self.fields.mail_password = Fields::default().mail_password;
    }
}
