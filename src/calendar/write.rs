//! Writes events as an iCalendar file (RFC 5545): the export and the backup
//! of the user's own calendar.
//!
//! What [`write`] gives, [`ical::parse`](super::ical::parse) reads back as
//! the same events, and other calendar programs can import it. Text is
//! escaped, lines end in CR LF and are folded at 75 bytes without cutting a
//! character in two, and nothing an event holds can start a line of its
//! own.
//!
//! Zones are written by name only. A time in `Europe/Brussels` says so in
//! its `TZID`, without a `VTIMEZONE` that spells out the rules of that zone:
//! the engine has those rules from the system, not from here. Programs that
//! know zone names, which the common ones do, read the times as meant.

mod value;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_lines;

use self::value::{duration, escaped, instant, link, rule, when};
use super::date::Timestamp;
use super::event::{Event, EventTime, Reminder, Status, Task, When};

/// Who made the file, as the format asks.
const PRODUCT: &str = "-//Notch//Calendar//EN";
/// The longest line in bytes, without its line ending.
const MAX_LINE_BYTES: usize = 75;
const LINE_END: &str = "\r\n";

/// A calendar file with the given events. `name` is the name programs show
/// for the calendar, and `stamp` the moment of writing, which the format
/// wants on every event.
pub fn write(events: &[Event], name: Option<&str>, stamp: Timestamp) -> String {
    let mut out = Writer::default();
    out.line("BEGIN:VCALENDAR");
    out.line("VERSION:2.0");
    out.line(&format!("PRODID:{PRODUCT}"));
    out.line("CALSCALE:GREGORIAN");
    if let Some(name) = name.filter(|name| !name.trim().is_empty()) {
        out.line(&format!("X-WR-CALNAME:{}", escaped(name)));
    }
    let stamp = instant(stamp);
    for event in events {
        out.event(event, &stamp);
    }
    out.line("END:VCALENDAR");
    out.text
}

/// Adds one line to `text`, folded when it is long: the rest goes on lines
/// that start with a space.
pub(crate) fn add_line(text: &mut String, line: &str) {
    let mut rest = line;
    let mut room = MAX_LINE_BYTES;
    while rest.len() > room {
        let mut cut = room;
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        text.push_str(&rest[..cut]);
        text.push_str(LINE_END);
        text.push(' ');
        rest = &rest[cut..];
        // The space at the start counts.
        room = MAX_LINE_BYTES - 1;
    }
    text.push_str(rest);
    text.push_str(LINE_END);
}

#[derive(Default)]
struct Writer {
    text: String,
}

impl Writer {
    fn line(&mut self, line: &str) {
        add_line(&mut self.text, line);
    }

    fn event(&mut self, event: &Event, stamp: &str) {
        let (component, end) = match event.task {
            Some(_) => ("VTODO", "DUE"),
            None => ("VEVENT", "DTEND"),
        };
        self.line(&format!("BEGIN:{component}"));
        self.line(&format!("UID:{}", escaped(&event.uid)));
        self.line(&format!("DTSTAMP:{stamp}"));
        match &event.time {
            EventTime::AllDay { start, end: last } => {
                // A to-do is due on its day, an event ends after its last.
                let last = if event.task.is_some() { start } else { last };
                self.line(&when("DTSTART", &When::Day(*start)));
                self.line(&when(end, &When::Day(*last)));
            }
            EventTime::Timed { start, end: last } => {
                self.line(&when("DTSTART", &When::Time(start.clone())));
                self.line(&when(end, &When::Time(last.clone())));
            }
        }
        if let Some(replaced) = &event.recurrence_id {
            self.line(&when("RECURRENCE-ID", replaced));
        }
        self.texts(event);
        if let Some(repeat) = &event.recurrence.rule {
            self.line(&format!("RRULE:{}", rule(repeat)));
        }
        for extra in &event.recurrence.extra {
            self.line(&when("RDATE", extra));
        }
        for excluded in &event.recurrence.excluded {
            self.line(&when("EXDATE", excluded));
        }
        match event.status {
            Status::Confirmed if event.task == Some(Task::Done) => self.line("STATUS:COMPLETED"),
            Status::Confirmed => {}
            Status::Tentative => self.line("STATUS:TENTATIVE"),
            Status::Cancelled => self.line("STATUS:CANCELLED"),
        }
        if event.transparent {
            self.line("TRANSP:TRANSPARENT");
        }
        if event.sequence > 0 {
            self.line(&format!("SEQUENCE:{}", event.sequence));
        }
        for reminder in &event.reminders {
            self.reminder(reminder, &event.summary);
        }
        self.line(&format!("END:{component}"));
    }

    /// What somebody wrote in the event. Empty ones are left out.
    fn texts(&mut self, event: &Event) {
        let texts = [
            ("SUMMARY", escaped(&event.summary)),
            ("LOCATION", escaped(&event.location)),
            ("DESCRIPTION", escaped(&event.description)),
            ("URL", link(&event.url)),
        ];
        for (name, text) in texts {
            if !text.is_empty() {
                self.line(&format!("{name}:{text}"));
            }
        }
    }

    /// A reminder that shows the title of its event, as the format wants a
    /// text with every reminder that is shown.
    fn reminder(&mut self, reminder: &Reminder, summary: &str) {
        self.line("BEGIN:VALARM");
        self.line("ACTION:DISPLAY");
        self.line(&format!("DESCRIPTION:{}", escaped(summary)));
        self.line(&match reminder {
            Reminder::Relative {
                offset,
                from_end: false,
            } => format!("TRIGGER:{}", duration(*offset)),
            Reminder::Relative {
                offset,
                from_end: true,
            } => format!("TRIGGER;RELATED=END:{}", duration(*offset)),
            Reminder::At(at) => format!("TRIGGER;VALUE=DATE-TIME:{}", instant(*at)),
        });
        self.line("END:VALARM");
    }
}
