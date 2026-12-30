//! The calendar: a week around the [`Moment`] with a day that has it all.
//!
//! The viewer's own events are typed lines, read by the same reader the
//! calendar uses. The events of work come from a calendar that was added
//! by its link, which is where a meeting with a Join button comes from.

mod week;

use super::{Content, Moment, State};
use crate::calendar::agenda::Agenda;
use crate::calendar::date::{Span, Timestamp};
use crate::calendar::entry;
use crate::calendar::ical::Feed as Fetched;
use crate::calendar::store::Store;
use crate::calendar::sync::{Failure, FeedState};
use crate::calendar::zone::NamedZones;
use crate::strings::Lang;

pub use week::{JOIN_LINK, LINES, Line};

pub const STATES: &[State] = &State::ALL;

/// The colour of the calendar of work, as a number in the palette.
const WORK_COLOUR: u8 = 3;
const DAYS_PER_WEEK: u32 = 7;
/// When the calendar of work was last fetched: a while ago on an ordinary
/// day, and yesterday when fetching fails.
const FETCHED_AGO: Span = Span::minutes(12);
const STALE_AGO: Span = Span::hours(26);
const TRIED_AGO: Span = Span::minutes(2);
const FAILED_TRIES: u32 = 3;

/// How fetching one added calendar stands.
pub struct Feed {
    pub calendar: u32,
    pub state: FeedState,
    /// Why the last try failed, when it did.
    pub failure: Option<Failure>,
}

pub struct Sample {
    pub store: Store,
    /// The zones the events are read with.
    pub zones: NamedZones,
    pub feeds: Vec<Feed>,
    lang: Lang,
}

impl Sample {
    /// The instant the calendar is looked at.
    pub fn now(&self) -> Timestamp {
        Moment::NOW
    }

    /// The week around the moment, Monday first.
    pub fn agenda(&self) -> Agenda<'_> {
        Agenda::build(
            &self.store.sources(),
            &self.zones,
            Moment::ZONE,
            Moment::week_start(),
            DAYS_PER_WEEK,
        )
    }

    /// The sentence under a calendar that could not be fetched.
    pub fn problem(&self) -> Option<&'static str> {
        let failure = self.feeds.iter().find_map(|feed| feed.failure)?;
        Some(failure.sentence(self.lang))
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let subscribed = self.store.subscriptions();
        let events = subscribed
            .iter()
            .flat_map(|calendar| calendar.events.iter());
        let mut texts: Vec<String> = events
            .chain(self.store.own_events())
            .flat_map(|event| {
                [
                    &event.summary,
                    &event.location,
                    &event.description,
                    &event.url,
                ]
            })
            .chain(subscribed.iter().map(|calendar| &calendar.name))
            .cloned()
            .collect();
        texts.extend(self.problem().map(str::to_owned));
        texts
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut sample = Sample {
        store: Store::new(),
        zones: Moment::zones(),
        feeds: Vec::new(),
        lang,
    };
    if state == State::Empty {
        return Some(sample);
    }
    let context = Moment::entry_context();
    for line in LINES {
        let reading = entry::read(line.text.get(lang), &context);
        sample.store.create(reading.draft).ok()?;
    }
    let calendar = sample.store.subscribe(week::WORK.get(lang), WORK_COLOUR);
    let calendar = calendar.ok()?;
    if state != State::Waiting {
        let fetched = Fetched {
            events: week::work(lang, state == State::Busy),
            ..Fetched::default()
        };
        sample.store.refresh(calendar, fetched).ok()?;
    }
    sample.feeds.push(feed(calendar, state));
    Some(sample)
}

fn feed(calendar: u32, state: State) -> Feed {
    let ago = |span: Span| Some(Moment::NOW.plus(-span));
    let fetching = FeedState {
        asked: true,
        busy: true,
        ..FeedState::default()
    };
    let failing = FeedState {
        tried: ago(TRIED_AGO),
        fetched: ago(STALE_AGO),
        failures: FAILED_TRIES,
        ..FeedState::default()
    };
    let fine = FeedState {
        tried: ago(FETCHED_AGO),
        fetched: ago(FETCHED_AGO),
        ..FeedState::default()
    };
    let (state, failure) = match state {
        State::Waiting => (fetching, None),
        State::Failing => (failing, Some(Failure::Offline)),
        State::Full | State::Empty | State::Busy => (fine, None),
    };
    Feed {
        calendar,
        state,
        failure,
    }
}

#[cfg(test)]
mod tests;
