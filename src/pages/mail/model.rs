//! What the mail page is lent, and what it asks for. The app keeps the
//! connections and the messages; the page has no more than where it is
//! scrolled to.

use crate::mail::body::Body;
use crate::mail::{Failure, MailKey, Summary};

/// One message of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub key: MailKey,
    pub summary: Summary,
}

/// The text of the message that is open.
#[derive(Clone, Copy, Debug)]
pub enum Opened<'a> {
    /// It is on its way.
    Coming,
    /// It is no longer in the inbox.
    Gone,
    Text(&'a Body),
}

/// How things are with the accounts together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// At least one is being connected, and none failed.
    Coming,
    Ready,
    /// One or more could not be reached. The rest is there.
    Failed(Failure),
}

/// Everything the mail page shows. There is none without an account.
#[derive(Clone, Copy, Debug)]
pub struct MailModel<'a> {
    /// The newest messages of all inboxes, in the order they show.
    pub messages: &'a [Listed],
    pub open: Option<(MailKey, Opened<'a>)>,
    /// The address the open message came to, when there are several
    /// accounts.
    pub account: Option<&'a str>,
    /// The open message can be shown in the browser.
    pub has_web: bool,
    pub state: State,
}

impl<'a> MailModel<'a> {
    pub fn unread(&self) -> usize {
        let unread = self.messages.iter().filter(|one| one.summary.unread);
        unread.count()
    }

    /// The message that is open, as the list has it.
    pub fn opened(&self) -> Option<&'a Listed> {
        let (key, _) = self.open?;
        self.messages.iter().find(|one| one.key == key)
    }
}

/// What the mail page asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailEffect {
    /// Fetch this message and show it. That does not mark it as read.
    Open(MailKey),
    /// Mark it as read.
    Seen(MailKey),
    /// Show it in the browser, with the provider.
    Web(MailKey),
    /// Try the accounts again that could not be reached.
    Again,
}
