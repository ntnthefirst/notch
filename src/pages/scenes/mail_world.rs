//! The mail a scene or a test lends the mail page.

use crate::dev::sample::{State, mail};
use crate::mail::MailKey;
use crate::mail::body::Body;
use crate::pages::MailModel;
use crate::pages::mail::{Listed, Opened, State as Standing};
use crate::strings::Lang;

pub struct MailWorld {
    pub messages: Vec<Listed>,
    /// The open message, with its text once that is here.
    pub open: Option<(MailKey, Option<Body>)>,
    pub account: Option<String>,
    pub state: Standing,
}

impl MailWorld {
    pub fn new(lang: Lang, state: State) -> Option<Self> {
        let sample = mail::sample(state, lang)?;
        Some(Self {
            messages: sample.messages,
            open: sample.open,
            account: None,
            state: sample.state,
        })
    }

    pub(super) fn lend(&self) -> MailModel<'_> {
        let open = self.open.as_ref().map(|(key, body)| {
            let text = body.as_ref().map_or(Opened::Coming, Opened::Text);
            (*key, text)
        });
        MailModel {
            messages: &self.messages,
            open,
            account: self.account.as_deref(),
            has_web: true,
            state: self.state,
        }
    }
}
