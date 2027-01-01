//! Writes what the user changed into an event as a server has it.
//!
//! An event from a server can hold a lot Notch does not know: who is
//! invited, where it came from, what another program added. An edit
//! replaces only the lines of what was changed and leaves every other one
//! as it is, so nothing of that is lost.

use super::zone;
use crate::calendar::date::{Span, Timestamp};
use crate::calendar::event::{Event, EventTime, ZoneRef, ZonedTime};
use crate::calendar::rrule::{End, Until};
use crate::calendar::write::{add_line, write};
use crate::calendar::zone::Zones;

/// What makes the lines of a file.
pub struct Pen<'a> {
    pub zones: &'a dyn Zones,
    /// The moment of writing.
    pub stamp: Timestamp,
}

impl Pen<'_> {
    /// A calendar file with one new event in it.
    pub fn create(&self, event: &Event) -> String {
        let mut event = event.clone();
        self.end_in_utc(&mut event);
        let text = write(std::slice::from_ref(&event), None, self.stamp);
        let zones = self.definitions(&event, "");
        text.replacen("BEGIN:VEVENT", &format!("{zones}BEGIN:VEVENT"), 1)
    }

    /// `data` with the one event in it changed from `old` to `new`. `None`
    /// when there is not exactly one.
    pub fn edit(&self, data: &str, old: &Event, new: &Event) -> Option<String> {
        let lines = unfolded(data);
        let begins = |line: &&String| line.eq_ignore_ascii_case("BEGIN:VEVENT");
        if lines.iter().filter(begins).count() != 1 {
            return None;
        }
        let mut new = new.clone();
        self.end_in_utc(&mut new);
        let replaced = replaced(old, &new);
        let alarms = old.reminders != new.reminders;
        let fresh = fresh_lines(
            &unfolded(&write(std::slice::from_ref(&new), None, self.stamp)),
            &replaced,
            alarms,
        );
        let mut definitions = self.definitions(&new, data);
        let mut out = String::with_capacity(data.len() + definitions.len());
        let mut inside = Vec::new();
        let mut at = 0;
        while let Some(line) = lines.get(at) {
            if let Some(name) = part_of(line, "BEGIN:") {
                if name == "VEVENT" {
                    out.push_str(&std::mem::take(&mut definitions));
                }
                if name == "VALARM" && alarms {
                    let end = alarm_end(&lines, at)?;
                    if is_shown(&lines[at..end]) {
                        at = end;
                        continue;
                    }
                }
                inside.push(name);
            } else if let Some(name) = part_of(line, "END:") {
                if inside.pop()? != name {
                    return None;
                }
                if name == "VEVENT" {
                    for line in &fresh {
                        add_line(&mut out, line);
                    }
                }
            } else if inside.last().is_some_and(|name| name == "VEVENT")
                && replaced.contains(&name_of(line).as_str())
            {
                at += 1;
                continue;
            }
            add_line(&mut out, line);
            at += 1;
        }
        inside.is_empty().then_some(out)
    }

    /// The zones the times of `event` are in, for those `data` does not
    /// define.
    fn definitions(&self, event: &Event, data: &str) -> String {
        let EventTime::Timed { start, end } = &event.time else {
            return String::new();
        };
        let mut text = String::new();
        for time in [start, end] {
            let ZoneRef::Named(name) = &time.zone else {
                continue;
            };
            let title = format!("TZID:{name}\r\n");
            if data.contains(title.trim_end()) || text.contains(&title) {
                continue;
            }
            let year = time.local.date().year();
            text.push_str(&zone::define(self.zones, name, year).unwrap_or_default());
        }
        text
    }

    /// The end of a repeat rule goes in UTC when the event has a zone: the
    /// format asks for it, and some servers refuse anything else.
    fn end_in_utc(&self, event: &mut Event) {
        let EventTime::Timed { start, .. } = &event.time else {
            return;
        };
        let ZonedTime {
            zone: ZoneRef::Named(zone),
            ..
        } = start
        else {
            return;
        };
        let Some(rule) = &mut event.recurrence.rule else {
            return;
        };
        let last = match rule.end {
            End::Until(Until::Day(day)) => day.add_days(1).midnight().plus(Span::seconds(-1)),
            End::Until(Until::Local(reading)) => reading,
            _ => return,
        };
        if let Some(found) = self.zones.to_utc(zone, last) {
            rule.end = End::Until(Until::Utc(found.instant()));
        }
    }
}

/// The properties an edit from `old` to `new` writes anew.
fn replaced(old: &Event, new: &Event) -> Vec<&'static str> {
    let mut names = vec!["DTSTAMP", "LAST-MODIFIED", "SEQUENCE"];
    if old.summary != new.summary {
        names.push("SUMMARY");
    }
    if old.location != new.location {
        // Apple keeps the place a second time, with its spot on the map.
        names.extend(["LOCATION", "X-APPLE-STRUCTURED-LOCATION"]);
    }
    if old.description != new.description {
        names.extend(["DESCRIPTION", "X-ALT-DESC"]);
    }
    if old.time != new.time {
        names.extend(["DTSTART", "DTEND", "DURATION"]);
    }
    if old.recurrence != new.recurrence {
        names.extend(["RRULE", "RDATE", "EXDATE", "EXRULE"]);
    }
    names
}

/// The lines of the properties `names` out of a file with one event, and
/// its reminders when `alarms` is set.
fn fresh_lines(lines: &[String], names: &[&str], alarms: bool) -> Vec<String> {
    let mut fresh = Vec::new();
    let mut in_alarm = false;
    for line in lines {
        let is_alarm = part_of(line, "BEGIN:").is_some_and(|name| name == "VALARM");
        in_alarm |= is_alarm;
        if in_alarm && alarms || !in_alarm && names.contains(&name_of(line).as_str()) {
            fresh.push(line.clone());
        }
        in_alarm &= part_of(line, "END:").is_none_or(|name| name != "VALARM");
    }
    fresh
}

/// Where the lines behind the alarm that begins at `at` start.
fn alarm_end(lines: &[String], at: usize) -> Option<usize> {
    let is_end = |line: &String| line.eq_ignore_ascii_case("END:VALARM");
    lines[at..].iter().position(is_end).map(|end| at + end + 1)
}

/// Whether an alarm is one that shows or sounds, and not one that sends a
/// mail. Only those are what the user sees and changes as reminders.
fn is_shown(alarm: &[String]) -> bool {
    let silent = ["ACTION:NONE", "ACTION:EMAIL", "ACTION:PROCEDURE"];
    !alarm.iter().any(|line| {
        silent
            .iter()
            .any(|silent| line.eq_ignore_ascii_case(silent))
    })
}

/// What follows `start` in a line such as `BEGIN:VEVENT`, in capitals.
fn part_of(line: &str, start: &str) -> Option<String> {
    let found = line.get(..start.len())?.eq_ignore_ascii_case(start);
    found.then(|| line[start.len()..].trim().to_ascii_uppercase())
}

/// The name of the property on a line, in capitals.
fn name_of(line: &str) -> String {
    let end = line.find([':', ';']).unwrap_or(line.len());
    line[..end].to_ascii_uppercase()
}

/// The lines of a file, each with the pieces it was folded into put
/// together again.
fn unfolded(data: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in data.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        match (line.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ if line.is_empty() => {}
            _ => lines.push(line.to_owned()),
        }
    }
    lines
}

/// Whether a file has one event that happens once: the only kind that is
/// changed from here.
pub fn is_single(events: &[Event]) -> bool {
    let alone = |event: &Event| event.recurrence.is_empty() && event.recurrence_id.is_none();
    matches!(events, [event] if alone(event))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::event::Reminder;
    use crate::calendar::ical;
    use crate::calendar::rrule::{Frequency, Rule};
    use crate::calendar::testing::{BRUSSELS, at, utc, zones};

    const INVITE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 27//EN\r\n\
        BEGIN:VEVENT\r\nUID:a-1\r\nDTSTAMP:20260101T000000Z\r\n\
        DTSTART:20260304T090000Z\r\nDURATION:PT1H\r\nSUMMARY:Overleg\r\n\
        LOCATION:Zaal 1\r\nX-APPLE-STRUCTURED-LOCATION;VALUE=URI:geo:1,2\r\n\
        ORGANIZER;CN=\"Sam, Peeters\":mailto:sam@example.com\r\n\
        ATTENDEE;PARTSTAT=ACCEPTED:mailto:een.heel.lang.adres.dat.gevouwen.wordt@ex\r\n ample.com\r\n\
        SEQUENCE:4\r\n\
        BEGIN:VALARM\r\nACTION:EMAIL\r\nSUMMARY:Mail\r\nTRIGGER:-P1D\r\nEND:VALARM\r\n\
        BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:x\r\nTRIGGER:-PT5M\r\nEND:VALARM\r\n\
        END:VEVENT\r\nEND:VCALENDAR\r\n";

    fn event(data: &str) -> Event {
        let mut events = ical::parse(data.as_bytes()).unwrap().events;
        assert_eq!(events.len(), 1);
        events.remove(0)
    }

    fn edit(data: &str, change: impl FnOnce(&mut Event)) -> String {
        let old = event(data);
        let mut new = old.clone();
        change(&mut new);
        new.sequence += 1;
        let pen = Pen {
            zones: &zones(),
            stamp: utc(2026, 3, 1, 0, 0),
        };
        let text = pen.edit(data, &old, &new).unwrap();
        assert_eq!(event(&text), new);
        text
    }

    fn brussels(hour: u8) -> ZonedTime {
        ZonedTime {
            local: at(2026, 7, 1, hour, 0),
            zone: ZoneRef::Named(BRUSSELS.to_owned()),
        }
    }

    #[test]
    fn a_new_title_leaves_everything_else_alone() {
        let text = edit(INVITE, |event| event.summary = "Overleg, kort".to_owned());
        assert!(text.contains("SUMMARY:Overleg\\, kort\r\n"));
        assert!(text.contains("SEQUENCE:5\r\n") && !text.contains("SEQUENCE:4"));
        assert!(text.contains("DTSTAMP:20260301T000000Z"));
        for line in unfolded(INVITE) {
            let changed = ["SUMMARY:Overleg", "SEQUENCE", "DTSTAMP"];
            if !changed.iter().any(|name| line.starts_with(name)) {
                assert!(unfolded(&text).contains(&line), "{line}");
            }
        }
        assert!(text.lines().all(|line| line.len() <= 75));
    }

    #[test]
    fn a_new_time_comes_with_its_zone_and_without_the_old_length() {
        let text = edit(INVITE, |event| {
            event.time = EventTime::Timed {
                start: brussels(9),
                end: brussels(10),
            };
        });
        assert!(text.contains("DTSTART;TZID=Europe/Brussels:20260701T090000"));
        assert!(!text.contains("DURATION"));
        assert_eq!(text.matches("BEGIN:VTIMEZONE").count(), 1);
        // A zone that is defined already is not defined twice.
        let again = edit(&text, |event| {
            event.time = EventTime::Timed {
                start: brussels(11),
                end: brussels(12),
            };
        });
        assert_eq!(again.matches("BEGIN:VTIMEZONE").count(), 1);
    }

    #[test]
    fn new_reminders_leave_the_mails_of_the_server_alone() {
        let text = edit(INVITE, |event| {
            event.reminders = vec![Reminder::before_start(Span::minutes(10))];
        });
        assert!(text.contains("TRIGGER:-PT10M") && !text.contains("TRIGGER:-PT5M"));
        assert!(text.contains("ACTION:EMAIL\r\nSUMMARY:Mail"));
        let none = edit(&text, |event| event.reminders.clear());
        assert_eq!(none.matches("BEGIN:VALARM").count(), 1);
    }

    #[test]
    fn an_event_can_be_made_to_repeat() {
        let text = edit(INVITE, |event| {
            event.recurrence.rule = Some(Rule::new(Frequency::Weekly));
        });
        assert!(text.contains("RRULE:FREQ=WEEKLY\r\n"));
    }

    #[test]
    fn a_new_place_takes_the_old_spot_on_the_map_with_it() {
        let text = edit(INVITE, |event| event.location = "Zaal 2".to_owned());
        assert!(!text.contains("STRUCTURED"));
        assert!(text.contains("LOCATION:Zaal 2"));
    }

    #[test]
    fn a_file_with_more_than_one_event_or_none_is_left_alone() {
        let old = event(INVITE);
        let pen = Pen {
            zones: &zones(),
            stamp: utc(2026, 3, 1, 0, 0),
        };
        let second = "BEGIN:VEVENT\r\nUID:b\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let two = INVITE.replace("END:VCALENDAR", second);
        for data in [two.as_str(), "BEGIN:VCALENDAR\r\nEND:VCALENDAR", "", "x"] {
            assert!(pen.edit(data, &old, &old).is_none());
        }
        let cut = &INVITE[..INVITE.len() - 20];
        assert!(pen.edit(cut, &old, &old).is_none());
    }

    #[test]
    fn a_new_event_has_its_zone_and_ends_its_rule_in_utc() {
        let time = EventTime::Timed {
            start: brussels(9),
            end: brussels(10),
        };
        let mut new = Event::new("notch-x".to_owned(), "Yoga".to_owned(), time);
        let mut rule = Rule::new(Frequency::Weekly);
        rule.end = End::Until(Until::Day(at(2026, 8, 1, 0, 0).date()));
        new.recurrence.rule = Some(rule);
        let pen = Pen {
            zones: &zones(),
            stamp: utc(2026, 3, 1, 0, 0),
        };
        let text = pen.create(&new);
        assert!(text.contains("UNTIL=20260801T215959Z"), "{text}");
        let zone = text.find("BEGIN:VTIMEZONE").unwrap();
        assert!(zone < text.find("BEGIN:VEVENT").unwrap());
        assert!(!text.contains("METHOD"));
        let read = ical::parse(text.as_bytes()).unwrap();
        assert!(!is_single(&read.events));
        assert!(is_single(&[event(INVITE)]));
    }
}
