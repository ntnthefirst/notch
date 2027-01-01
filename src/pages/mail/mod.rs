//! The mail page: the newest messages on the left, the one that was
//! chosen on the right as calm plain text. Nothing opens by itself, no
//! picture is fetched, and nothing is sent, moved or deleted.

mod list;
pub mod model;
mod reader;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use super::context::Context;
use super::effect::{Effect, Link, Reply};
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use crate::icons::Icon;
use crate::mail::body::Piece;
use crate::mail::{Failure, MailKey};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::mail::LIST_WIDTH;
use crate::theme::pages::ZONE_GAP;
use crate::ui::{Action, Id, Key, Status, Stroke, Tone, Ui};
pub use model::{Listed, MailEffect, MailModel, Opened, State};

/// Every element of the page is named under this.
const MAIL: Id = Id::new("mail");
const AGAIN: Id = MAIL.child("again");
const SETTINGS: Id = MAIL.child("settings");

/// The mail page. It keeps where the list and the message are scrolled to.
#[derive(Debug, Default)]
pub struct Mail {
    list: list::List,
    reader: reader::Reader,
}

/// The row of this message.
pub fn row_id(key: MailKey) -> Id {
    let account = list::ROWS.item(u64::from(key.account));
    account.item(u64::from(key.uid))
}

/// What went wrong, with what the user can do about it: try again, or
/// give another password.
fn failed(why: Failure, cx: &Context<'_>) -> Status<'static> {
    let status = Status::failed(why.sentence(cx.lang), "").icon(Icon::Warning, Tone::Warning);
    if why.can_pass() {
        status.action(AGAIN, Text::MailAgain.get(cx.lang))
    } else {
        status.action(SETTINGS, Text::PrefsTitle.get(cx.lang))
    }
}

/// What stands in place of the list while there are no messages.
fn nothing(state: State, cx: &Context<'_>) -> Status<'static> {
    match state {
        State::Coming => Status::loading(Text::MailLoading.get(cx.lang)),
        State::Ready => {
            let status = Status::empty(Text::MailEmpty.get(cx.lang), "");
            status.icon(Icon::Mail, Tone::Tertiary)
        }
        State::Failed(why) => failed(why, cx),
    }
}

impl Page for Mail {
    fn id(&self) -> PageId {
        PageId::Mail
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let area = place.area();
        let Some(mail) = cx.models.mail else {
            let status = nothing(State::Coming, cx);
            return ui.status(MAIL.child("nothing"), area, status);
        };
        if mail.messages.is_empty() && mail.open.is_none() {
            return ui.status(MAIL.child("nothing"), area, nothing(mail.state, cx));
        }
        let (list, rest) = area.split_left(LIST_WIDTH, 2.0 * ZONE_GAP);
        hairline_between(ui, list, rest);
        self.list.draw(ui, list, &mail, cx)?;
        self.reader.draw(ui, rest, &mail, cx)
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let (Some(mail), Action::Activate(id)) = (cx.models.mail, action) else {
            return;
        };
        let ask = |reply: &mut Reply<'_>, effect| reply.ask(Effect::Mail(effect));
        let open = mail.open.map(|(key, _)| key);
        match (id, open) {
            (AGAIN, _) => ask(reply, MailEffect::Again),
            (SETTINGS, _) => reply.ask(Effect::ShowSettings),
            (reader::WEB, Some(key)) => ask(reply, MailEffect::Web(key)),
            (reader::SEEN, Some(key)) => ask(reply, MailEffect::Seen(key)),
            _ => {
                let row = mail.messages.iter().find(|one| row_id(one.key) == id);
                if let Some(row) = row {
                    ask(reply, MailEffect::Open(row.key));
                } else {
                    reply.asks(link(&mail, id).map(Effect::OpenLink));
                }
            }
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, _reply: &mut Reply<'_>) -> bool {
        match input {
            Loose::Wheel(wheel) => {
                let on_list = self
                    .list
                    .area
                    .is_some_and(|area| wheel.at.x <= area.right());
                let scroll = if on_list {
                    &mut self.list.scroll
                } else {
                    &mut self.reader.scroll
                };
                wheel.scroll(scroll, cx)
            }
            // Space reads on, as in every mail program. On a button or a
            // row it never gets here: there it presses.
            Loose::Key(Stroke {
                key: Key::Space, ..
            }) => self.reader.read_on(cx),
            Loose::Key(_) | Loose::Text(_) => false,
        }
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        Wants::NONE.with(Want::Mail)
    }
}

/// The link behind the element `id` of the open message.
fn link(mail: &MailModel<'_>, id: Id) -> Option<Link> {
    let Some((_, Opened::Text(body))) = mail.open else {
        return None;
    };
    let at = (0..body.pieces.len()).find(|at| reader::piece_id(*at) == id)?;
    match &body.pieces[at] {
        Piece::Link { url, .. } => Link::parse(url.as_str()),
        Piece::Text(_) => None,
    }
}
