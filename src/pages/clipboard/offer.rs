//! The one thing an item offers to do, as this page can have it done. It
//! is worked out again when the user clicks, against the model of then.

use super::model::ClipEffect;
use super::words;
use crate::calendar::entry::{self, Context as Reader, PartKind};
use crate::clipboard::calc::Decimal;
use crate::clipboard::item::Item;
use crate::clipboard::suggest::{self, Action};
use crate::pages::calendar::CalendarEffect;
use crate::pages::context::Context;
use crate::pages::effect::{Effect, Link};
use crate::strings::{Lang, Text};

/// A button beside an item, and what a click on it asks for.
pub(super) struct Offer {
    pub label: Text,
    pub effect: Effect,
    /// What the click would put on the clipboard: the answer to a sum, a
    /// colour in another notation.
    pub result: Option<String>,
}

pub(super) fn of(item: &Item, cx: &Context<'_>) -> Option<Offer> {
    let decimal = match cx.lang {
        Lang::Nl => Decimal::Comma,
        Lang::En => Decimal::Point,
    };
    let suggestion = suggest::suggest(item, decimal)?;
    let mut result = None;
    let effect = match suggestion.action {
        // Only what the app will open gets a button: `https` to a server
        // on the internet.
        Action::OpenLink(url) => Effect::OpenLink(Link::parse(&url)?),
        Action::OpenMap(place) => Effect::OpenLink(Link::parse(&words::map_address(&place))?),
        Action::CopyText(text) => {
            result = Some(text.clone());
            Effect::CopyText(text.into())
        }
        Action::AddToCalendar(_) => add_to_calendar(item.text()?, cx)?,
    };
    Some(Offer {
        label: suggestion.label,
        effect,
        result,
    })
}

/// An entry at the moment the text names, read as the calendar reads a
/// typed line. Offered only when the calendar understands all of it.
fn add_to_calendar(text: &str, cx: &Context<'_>) -> Option<Effect> {
    let planner = cx.models.planner?;
    let reader = Reader {
        now: cx.wall.local,
        zone: planner.zone.clone(),
        order: planner.order,
    };
    let reading = entry::read(text, &reader);
    let dated = |kind| matches!(kind, PartKind::Date | PartKind::Time);
    let understood = reading.parts.iter().any(|part| dated(part.kind));
    let mut draft = reading.draft;
    if !understood || !draft.summary.is_empty() {
        return None;
    }
    draft.summary = Text::ClipAppointment.get(cx.lang).to_owned();
    Some(Effect::Calendar(CalendarEffect::Add(Box::new(draft))))
}

/// Whether the click leaves something behind that a second one would do
/// again.
pub(super) fn adds(offer: &Offer) -> bool {
    matches!(offer.effect, Effect::Calendar(_))
}

/// The page's own wish, as an effect.
pub(in crate::pages) const fn wish(effect: ClipEffect) -> Effect {
    Effect::Clipboard(effect)
}
