//! Reads iCalendar feeds (RFC 5545) as Google, Outlook and Apple publish
//! them.
//!
//! The parser is forgiving: properties and components it has no use for are
//! ignored, an event it cannot make sense of is left out and counted, and
//! no input makes it panic or work without bound. See
//! [`limits`](super::limits) for what it accepts.

mod event;
mod line;
mod recur;
mod timezone;
mod value;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_feeds;
#[cfg(test)]
mod tests_values;

use std::fmt;

use self::event::{AlarmBuilder, EventBuilder};
use self::line::{ContentLine, Unfolder};
use self::timezone::{ObservanceBuilder, ZoneBuilder};
use super::event::Event;
use super::limits::{MAX_EVENTS, MAX_FEED_BYTES, MAX_NESTING, MAX_TITLE_CHARS, MAX_ZONES};
use super::zone::NamedZones;
use crate::strings::{Lang, Text};

/// What a feed holds.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Feed {
    /// The name the feed gives itself, if it does.
    pub name: Option<String>,
    pub events: Vec<Event>,
    /// The time zones the feed defines for its own events.
    pub zones: NamedZones,
    /// Events left out: those without a usable start, cut off by the end of
    /// the feed, or beyond the number of events a feed may hold.
    pub skipped: usize,
    /// Events kept as a single occurrence because their repeat rule could
    /// not be followed.
    pub rules_left_out: usize,
}

/// Counts only; the name of a calendar is not for logs.
impl fmt::Debug for Feed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feed")
            .field("events", &self.events.len())
            .field("zones", &self.zones.len())
            .field("skipped", &self.skipped)
            .field("rules_left_out", &self.rules_left_out)
            .finish_non_exhaustive()
    }
}

/// Why a feed was not read at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedError {
    TooLarge,
    /// The data is something else, such as a web page.
    NotACalendar,
}

impl FeedError {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> &'static str {
        match self {
            Self::TooLarge => Text::CalendarTooLarge.get(lang),
            Self::NotACalendar => Text::CalendarNotACalendar.get(lang),
        }
    }
}

/// Reads a feed. Text that is not valid UTF-8 is read as well as it can be.
pub fn parse(feed: &[u8]) -> Result<Feed, FeedError> {
    if feed.len() > MAX_FEED_BYTES {
        return Err(FeedError::TooLarge);
    }
    let mut parser = Parser::default();
    let mut lines = Unfolder::new(feed);
    let mut bytes = Vec::new();
    while lines.next_line(&mut bytes) {
        let text = String::from_utf8_lossy(&bytes);
        if let Some(line) = ContentLine::parse(&text) {
            parser.line(&line);
        }
    }
    parser.finish()
}

/// A component that is being read.
enum Open {
    Calendar,
    Event(Box<EventBuilder>),
    Alarm(AlarmBuilder),
    Zone(ZoneBuilder),
    Observance(ObservanceBuilder),
    /// Something the engine has no use for, such as a journal.
    Other,
}

#[derive(Default)]
struct Parser {
    feed: Feed,
    saw_calendar: bool,
    /// The components that are open, outermost first, with their names.
    open: Vec<(String, Open)>,
    /// How many components are open beyond the nesting limit.
    too_deep: usize,
}

impl Parser {
    fn line(&mut self, line: &ContentLine) {
        if line.is("BEGIN") {
            self.begin(line.value.trim());
        } else if line.is("END") {
            self.end(line.value.trim());
        } else if self.too_deep == 0 {
            self.property(line);
        }
    }

    fn begin(&mut self, name: &str) {
        if self.open.len() >= MAX_NESTING {
            self.too_deep += 1;
            return;
        }
        let inside = self.open.last().map(|(_, open)| open);
        let open = match (name.to_ascii_uppercase().as_str(), inside) {
            ("VCALENDAR", _) => {
                self.saw_calendar = true;
                Open::Calendar
            }
            ("VEVENT", None | Some(Open::Calendar)) => Open::Event(Box::default()),
            ("VTODO", None | Some(Open::Calendar)) => Open::Event(Box::new(EventBuilder::to_do())),
            ("VALARM", Some(Open::Event(_))) => Open::Alarm(AlarmBuilder::default()),
            ("VTIMEZONE", None | Some(Open::Calendar)) => Open::Zone(ZoneBuilder::default()),
            ("STANDARD" | "DAYLIGHT", Some(Open::Zone(_))) => {
                Open::Observance(ObservanceBuilder::default())
            }
            _ => Open::Other,
        };
        self.open.push((name.to_ascii_uppercase(), open));
    }

    fn end(&mut self, name: &str) {
        if self.too_deep > 0 {
            self.too_deep -= 1;
            return;
        }
        // An end without its begin is ignored. An end that skips over
        // components left open closes those as well.
        let Some(depth) = self
            .open
            .iter()
            .rposition(|(open, _)| open.eq_ignore_ascii_case(name))
        else {
            return;
        };
        while self.open.len() > depth {
            if let Some((_, open)) = self.open.pop() {
                self.close(open);
            }
        }
    }

    fn close(&mut self, open: Open) {
        let parent = self.open.last_mut().map(|(_, parent)| parent);
        match (open, parent) {
            (Open::Event(event), _) if !event.is_dateless_task() => self.add_event(*event),
            (Open::Alarm(alarm), Some(Open::Event(event))) => {
                if let Some(reminder) = alarm.finish() {
                    event.reminder(reminder);
                }
            }
            (Open::Observance(part), Some(Open::Zone(zone))) => zone.observance(part),
            (Open::Zone(zone), _) => {
                if let Some((id, zone)) = zone.finish()
                    && self.feed.zones.len() < MAX_ZONES
                {
                    self.feed.zones.insert(id, zone);
                }
            }
            _ => {}
        }
    }

    fn add_event(&mut self, event: EventBuilder) {
        match event.finish() {
            Some(built) if self.feed.events.len() < MAX_EVENTS => {
                self.feed.rules_left_out += usize::from(built.rule_left_out);
                self.feed.events.push(built.event);
            }
            _ => self.feed.skipped += 1,
        }
    }

    fn property(&mut self, line: &ContentLine) {
        match self.open.last_mut().map(|(_, open)| open) {
            Some(Open::Event(event)) => event.property(line),
            Some(Open::Alarm(alarm)) => alarm.property(line),
            Some(Open::Zone(zone)) => zone.property(line),
            Some(Open::Observance(part)) => part.property(line),
            Some(Open::Calendar) if line.is("X-WR-CALNAME") => {
                let name = value::text(line.value, MAX_TITLE_CHARS);
                self.feed.name = Some(name).filter(|name| !name.trim().is_empty());
            }
            _ => {}
        }
    }

    fn finish(mut self) -> Result<Feed, FeedError> {
        // A feed that stops in the middle of an event has lost that event.
        let cut_off = self
            .open
            .iter()
            .filter(|(_, open)| matches!(open, Open::Event(_)))
            .count();
        self.feed.skipped += cut_off;
        if !self.saw_calendar && self.feed.events.is_empty() {
            return Err(FeedError::NotACalendar);
        }
        Ok(self.feed)
    }
}
