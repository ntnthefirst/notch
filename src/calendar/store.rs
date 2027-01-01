//! The calendars the app keeps: the user's own events and the calendars
//! subscribed to. This is the model only. Saving it and fetching feeds
//! happen elsewhere, which is why everything in here is plain data.

#[cfg(test)]
mod tests;

use std::fmt;
use std::sync::Arc;

use super::agenda::{CalendarId, Source};
use super::event::{Event, EventTime, Reminder, Task, When};
use super::ical::Feed;
use super::limits::{
    MAX_CALENDARS, MAX_DESCRIPTION_CHARS, MAX_EVENTS, MAX_RECURRENCE_DATES, MAX_REMINDERS,
    MAX_RULE_LIST, MAX_TITLE_CHARS,
};
use super::rrule::Rule;
use super::zone::NamedZones;
use crate::strings::{Lang, Text};

/// Which colour of the palette the user's own events have.
pub const OWN_COLOUR: u8 = 0;
/// What the identifiers of the user's own events start with.
const UID_PREFIX: &str = "notch-";

/// A calendar the user subscribed to.
#[derive(Clone, PartialEq, Eq)]
pub struct Subscription {
    /// Stays the same for as long as the subscription exists. The link of
    /// the calendar is kept elsewhere under this number.
    pub id: u32,
    pub name: String,
    /// Which colour of the palette the calendar has.
    pub colour: u8,
    /// Shared, so a copy of the store for another thread costs little
    /// however much a feed holds.
    pub events: Arc<Vec<Event>>,
    /// The time zones its feed defines.
    pub zones: NamedZones,
}

/// Without its name, which is not for logs.
impl fmt::Debug for Subscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subscription")
            .field("id", &self.id)
            .field("colour", &self.colour)
            .field("events", &self.events.len())
            .finish_non_exhaustive()
    }
}

/// An event as the user enters it.
#[derive(Clone, PartialEq, Eq)]
pub struct Draft {
    pub summary: String,
    pub location: String,
    pub description: String,
    pub time: EventTime,
    pub rule: Option<Rule>,
    pub reminders: Vec<Reminder>,
    /// Set on a to-do, which does not repeat and has one moment.
    pub task: Option<Task>,
}

/// Without what the user wrote, which is not for logs.
impl fmt::Debug for Draft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Draft")
            .field("time", &self.time)
            .field("repeats", &self.rule.is_some())
            .field("reminders", &self.reminders.len())
            .finish_non_exhaustive()
    }
}

impl Draft {
    /// A draft with a title and a time and nothing else.
    pub fn new(summary: &str, time: EventTime) -> Self {
        Self {
            summary: summary.to_owned(),
            location: String::new(),
            description: String::new(),
            time,
            rule: None,
            reminders: Vec::new(),
            task: None,
        }
    }

    /// What the user would have entered to get this event, as the start of
    /// an edit.
    pub fn of(event: &Event) -> Self {
        Self {
            summary: event.summary.clone(),
            location: event.location.clone(),
            description: event.description.clone(),
            time: event.time.clone(),
            rule: event.recurrence.rule.clone(),
            reminders: event.reminders.clone(),
            task: event.task,
        }
    }
}

/// Why a change to the store was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    UnknownEvent,
    UnknownCalendar,
    EndBeforeStart,
    TooManyEvents,
    TooManyCalendars,
}

impl StoreError {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> &'static str {
        let text = match self {
            Self::UnknownEvent => Text::CalendarEventGone,
            Self::UnknownCalendar => Text::CalendarGone,
            Self::EndBeforeStart => Text::CalendarEndBeforeStart,
            Self::TooManyEvents => Text::CalendarFull,
            Self::TooManyCalendars => Text::CalendarTooMany,
        };
        text.get(lang)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Store {
    own: Vec<Event>,
    /// The number the next event of the user's own gets.
    serial: u64,
    subscriptions: Vec<Subscription>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    /// A store with what was saved earlier. `serial` is what
    /// [`Store::serial`] gave then; a lower one is corrected, so no two
    /// events ever get the same identifier.
    pub fn from_parts(own: Vec<Event>, serial: u64, subscriptions: Vec<Subscription>) -> Self {
        let used = own
            .iter()
            .filter_map(|event| event.uid.strip_prefix(UID_PREFIX)?.parse::<u64>().ok())
            .max();
        Self {
            serial: serial.max(used.map_or(0, |used| used.saturating_add(1))),
            own,
            subscriptions,
        }
    }

    /// The user's own events.
    pub fn own_events(&self) -> &[Event] {
        &self.own
    }

    /// To be saved along with the events and handed back to
    /// [`Store::from_parts`].
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// One of the user's own events.
    pub fn event(&self, uid: &str) -> Option<&Event> {
        self.own.iter().find(|event| event.uid == uid)
    }

    /// Adds an event of the user's own and returns it, with the identifier
    /// it got.
    pub fn create(&mut self, draft: Draft) -> Result<&Event, StoreError> {
        if self.own.len() >= MAX_EVENTS {
            return Err(StoreError::TooManyEvents);
        }
        let mut event = Event::new(
            format!("{UID_PREFIX}{}", self.serial),
            String::new(),
            draft.time.clone(),
        );
        fill(&mut event, draft)?;
        self.serial = self.serial.saturating_add(1);
        self.own.push(event);
        self.own.last().ok_or(StoreError::UnknownEvent)
    }

    /// Changes one of the user's own events to what the draft says.
    /// Occurrences that were skipped stay skipped as long as the event
    /// keeps its time and its repeat rule.
    pub fn edit(&mut self, uid: &str, draft: Draft) -> Result<&Event, StoreError> {
        let event = self.own_mut(uid)?;
        let same_times = event.time == draft.time && event.recurrence.rule == draft.rule;
        fill(event, draft)?;
        if !same_times {
            event.recurrence.excluded.clear();
        }
        event.sequence = event.sequence.saturating_add(1);
        Ok(event)
    }

    /// Ticks off one of the user's own to-dos, or opens it again.
    pub fn tick(&mut self, uid: &str) -> Result<(), StoreError> {
        let event = self.own_mut(uid)?;
        event.task = match event.task {
            Some(Task::Open) => Some(Task::Done),
            Some(Task::Done) => Some(Task::Open),
            None => return Err(StoreError::UnknownEvent),
        };
        event.sequence = event.sequence.saturating_add(1);
        Ok(())
    }

    /// Removes one of the user's own events and hands it back.
    pub fn delete(&mut self, uid: &str) -> Result<Event, StoreError> {
        let index = self.own.iter().position(|event| event.uid == uid);
        Ok(self.own.remove(index.ok_or(StoreError::UnknownEvent)?))
    }

    /// Puts back one of the user's own events as it was before it was
    /// deleted, or before one of its occurrences was skipped.
    pub fn restore(&mut self, event: Event) -> Result<(), StoreError> {
        if let Ok(now) = self.own_mut(&event.uid) {
            let sequence = now.sequence.saturating_add(1);
            *now = Event { sequence, ..event };
        } else if self.own.len() < MAX_EVENTS {
            self.own.push(event);
        } else {
            return Err(StoreError::TooManyEvents);
        }
        Ok(())
    }

    /// Takes one occurrence out of a repeating event of the user's own:
    /// the one that starts at `start`.
    pub fn skip(&mut self, uid: &str, start: When) -> Result<(), StoreError> {
        let event = self.own_mut(uid)?;
        let excluded = &mut event.recurrence.excluded;
        if !excluded.contains(&start) && excluded.len() < MAX_RECURRENCE_DATES {
            excluded.push(start);
            event.sequence = event.sequence.saturating_add(1);
        }
        Ok(())
    }

    /// The calendars subscribed to, in the order they were added.
    pub fn subscriptions(&self) -> &[Subscription] {
        &self.subscriptions
    }

    /// Adds an empty calendar and returns its number. Its events come in
    /// with [`Store::refresh`].
    pub fn subscribe(&mut self, name: &str, colour: u8) -> Result<u32, StoreError> {
        if self.subscriptions.len() >= MAX_CALENDARS {
            return Err(StoreError::TooManyCalendars);
        }
        let highest = self.subscriptions.iter().map(|calendar| calendar.id).max();
        let id = highest.map_or(Some(1), |highest| highest.checked_add(1));
        let id = id.ok_or(StoreError::TooManyCalendars)?;
        self.subscriptions.push(Subscription {
            id,
            name: one_line(name, MAX_TITLE_CHARS),
            colour,
            events: Arc::default(),
            zones: NamedZones::new(),
        });
        Ok(id)
    }

    /// Removes a calendar and hands it back.
    pub fn unsubscribe(&mut self, id: u32) -> Result<Subscription, StoreError> {
        let index = self
            .subscriptions
            .iter()
            .position(|calendar| calendar.id == id);
        Ok(self
            .subscriptions
            .remove(index.ok_or(StoreError::UnknownCalendar)?))
    }

    pub fn rename(&mut self, id: u32, name: &str) -> Result<(), StoreError> {
        self.subscription_mut(id)?.name = one_line(name, MAX_TITLE_CHARS);
        Ok(())
    }

    pub fn recolour(&mut self, id: u32, colour: u8) -> Result<(), StoreError> {
        self.subscription_mut(id)?.colour = colour;
        Ok(())
    }

    /// Replaces what a calendar holds by a feed that was just read. A
    /// calendar without a name takes the name the feed gives itself.
    pub fn refresh(&mut self, id: u32, feed: Feed) -> Result<(), StoreError> {
        let calendar = self.subscription_mut(id)?;
        if calendar.name.is_empty()
            && let Some(name) = &feed.name
        {
            calendar.name = one_line(name, MAX_TITLE_CHARS);
        }
        calendar.events = Arc::new(feed.events);
        calendar.zones = feed.zones;
        Ok(())
    }

    /// Every calendar as an agenda takes it in: the user's own first.
    pub fn sources(&self) -> Vec<Source<'_>> {
        let own = Source {
            calendar: CalendarId::Own,
            colour: OWN_COLOUR,
            events: &self.own,
            zones: None,
        };
        let subscribed = self.subscriptions.iter().map(|calendar| Source {
            calendar: CalendarId::Subscribed(calendar.id),
            colour: calendar.colour,
            events: &calendar.events,
            zones: Some(&calendar.zones),
        });
        std::iter::once(own).chain(subscribed).collect()
    }

    fn own_mut(&mut self, uid: &str) -> Result<&mut Event, StoreError> {
        let event = self.own.iter_mut().find(|event| event.uid == uid);
        event.ok_or(StoreError::UnknownEvent)
    }

    fn subscription_mut(&mut self, id: u32) -> Result<&mut Subscription, StoreError> {
        let calendar = self
            .subscriptions
            .iter_mut()
            .find(|calendar| calendar.id == id);
        calendar.ok_or(StoreError::UnknownCalendar)
    }
}

/// Puts what a draft says into an event, tidied up and within the limits
/// that hold for events from feeds too.
fn fill(event: &mut Event, draft: Draft) -> Result<(), StoreError> {
    let in_order = match &draft.time {
        EventTime::AllDay { start, end } => end > start,
        // Across two zones only the zone data can tell, and then a flight
        // that lands before it left on the clock is fine.
        EventTime::Timed { start, end } => start.zone != end.zone || end.local >= start.local,
    };
    if !in_order {
        return Err(StoreError::EndBeforeStart);
    }
    event.summary = one_line(&draft.summary, MAX_TITLE_CHARS);
    event.location = one_line(&draft.location, MAX_TITLE_CHARS);
    event.description = draft
        .description
        .trim()
        .chars()
        .filter(|character| *character == '\n' || !character.is_control())
        .take(MAX_DESCRIPTION_CHARS)
        .collect();
    event.time = draft.time;
    event.task = draft.task;
    // A to-do is due at one moment, and is ticked off once.
    if event.task.is_some()
        && let EventTime::Timed { start, end } = &mut event.time
    {
        *end = start.clone();
    }
    let rule = draft.rule.filter(|_| draft.task.is_none());
    event.recurrence.rule = rule.map(|mut rule| {
        rule.interval = rule.interval.max(1);
        rule.by_month.truncate(MAX_RULE_LIST);
        rule.by_month_day.truncate(MAX_RULE_LIST);
        rule.by_day.truncate(MAX_RULE_LIST);
        rule.by_set_pos.truncate(MAX_RULE_LIST);
        rule
    });
    event.reminders = draft.reminders;
    event.reminders.truncate(MAX_REMINDERS);
    Ok(())
}

/// Text for a single line: no line breaks or other control characters, and
/// not longer than `max_chars`.
fn one_line(text: &str, max_chars: usize) -> String {
    let plain = |character: char| {
        if character.is_control() {
            ' '
        } else {
            character
        }
    };
    text.trim().chars().map(plain).take(max_chars).collect()
}
