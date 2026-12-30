//! Events that are written and read back must come out the same.

use super::*;
use crate::calendar::date::{Span, Weekday};
use crate::calendar::event::{Recurrence, ZoneRef, ZonedTime};
use crate::calendar::ical;
use crate::calendar::rrule::{End, Frequency, Rule, Until, WeekdayNum};
use crate::calendar::testing::{BRUSSELS, NEW_YORK, at, date, events, utc};

fn stamp() -> Timestamp {
    utc(2026, 3, 4, 9, 0)
}

/// Writes the events and reads them back.
pub(super) fn round_trip(events: &[Event]) -> Vec<Event> {
    let written = write(events, None, stamp());
    let feed = ical::parse(written.as_bytes()).unwrap();
    assert_eq!(feed.skipped, 0);
    assert_eq!(feed.rules_left_out, 0);
    feed.events
}

fn assert_round_trips(events: &[Event]) {
    let back = round_trip(events);
    assert_eq!(back.len(), events.len());
    for (back, event) in back.iter().zip(events) {
        // `Debug` leaves the texts out, so compare the parts one by one
        // to see which one differs.
        assert_eq!(back.uid, event.uid);
        assert_eq!(back.summary, event.summary);
        assert_eq!(back.location, event.location);
        assert_eq!(back.description, event.description);
        assert_eq!(back.url, event.url);
        assert_eq!(back.time, event.time);
        assert_eq!(back.recurrence, event.recurrence);
        assert_eq!(back.recurrence_id, event.recurrence_id);
        assert!(back == event);
    }
}

fn zoned(local: crate::calendar::date::DateTime, zone: &str) -> ZonedTime {
    ZonedTime {
        local,
        zone: ZoneRef::Named(zone.to_owned()),
    }
}

pub(super) fn timed(uid: &str, summary: &str) -> Event {
    let time = EventTime::Timed {
        start: zoned(at(2026, 3, 5, 12, 0), BRUSSELS),
        end: zoned(at(2026, 3, 5, 13, 30), BRUSSELS),
    };
    Event::new(uid.to_owned(), summary.to_owned(), time)
}

#[test]
fn times_come_back_in_every_kind_of_zone() {
    let whole_days = EventTime::AllDay {
        start: date(2026, 6, 3),
        end: date(2026, 6, 6),
    };
    let plain = |zone: ZoneRef, hour: u8| ZonedTime {
        local: at(2026, 3, 5, hour, 0),
        zone,
    };
    let times = [
        whole_days,
        EventTime::AllDay {
            start: date(1, 1, 1),
            end: date(9999, 12, 31),
        },
        EventTime::Timed {
            start: plain(ZoneRef::Utc, 9),
            end: plain(ZoneRef::Utc, 10),
        },
        EventTime::Timed {
            start: plain(ZoneRef::Floating, 9),
            end: plain(ZoneRef::Floating, 10),
        },
        // A flight: it leaves on one clock and lands on another.
        EventTime::Timed {
            start: zoned(at(2026, 3, 5, 10, 15), BRUSSELS),
            end: zoned(at(2026, 3, 5, 12, 40), NEW_YORK),
        },
        // Names of Windows have spaces, offsets have a colon.
        EventTime::Timed {
            start: zoned(at(2026, 3, 5, 9, 0), "Romance Standard Time"),
            end: zoned(at(2026, 3, 5, 9, 0), "Romance Standard Time"),
        },
        EventTime::Timed {
            start: zoned(at(2026, 3, 5, 9, 0), "+02:00"),
            end: zoned(at(2026, 3, 5, 9, 30), "-05:30"),
        },
        EventTime::Timed {
            start: zoned(
                date(2026, 3, 5).at(crate::calendar::date::Time::new(23, 59, 59).unwrap()),
                BRUSSELS,
            ),
            end: zoned(at(2026, 3, 6, 0, 0), BRUSSELS),
        },
    ];
    let events: Vec<Event> = times
        .into_iter()
        .enumerate()
        .map(|(number, time)| Event::new(format!("time-{number}"), "Afspraak".to_owned(), time))
        .collect();
    assert_round_trips(&events);
}

#[test]
fn texts_come_back_whatever_is_in_them() {
    let texts = [
        "Lunch met Sam",
        "Eten; drinken, dansen",
        "C:\\map\\bestand",
        "een \\n die geen regeleinde is",
        "regel een\nregel twee\n\nregel vier",
        "eindigt op een backslash\\",
        "\\\\;\\,",
        "KOP:met dubbele punt",
        "\"tussen aanhalingstekens\"",
        "  spaties voor en na  ",
        "caf\u{e9} \u{2013} \u{65e5}\u{672c}\u{8a9e} \u{10348}",
        "BEGIN:VEVENT",
        "END:VCALENDAR",
    ];
    let events: Vec<Event> = texts
        .iter()
        .enumerate()
        .map(|(number, text)| {
            let mut event = timed(&format!("{text}-{number}"), text);
            event.location = (*text).to_owned();
            event.description = text.repeat(40);
            event
        })
        .collect();
    assert_round_trips(&events);
}

#[test]
fn links_are_written_as_they_are() {
    let links = [
        "https://example.com/agenda",
        "https://example.com/a,b;c?d=e,f&g=h;i#j",
        "https://example.com/pad%20met%20spaties",
        "https://example.com/een\\backslash",
    ];
    let events: Vec<Event> = links
        .iter()
        .map(|link| {
            let mut event = timed(link, "Overleg");
            event.url = (*link).to_owned();
            event
        })
        .collect();
    assert_round_trips(&events);
    // Other programs open the link as it stands in the file.
    let written = write(&events[1..2], None, stamp());
    assert!(written.contains("URL:https://example.com/a,b;c?d=e,f&g=h;i#j\r\n"));
}

fn rules() -> Vec<Rule> {
    let mut every_two_weeks = Rule::new(Frequency::Weekly);
    every_two_weeks.interval = 2;
    every_two_weeks.by_day = vec![
        WeekdayNum::every(Weekday::Monday),
        WeekdayNum::every(Weekday::Wednesday),
    ];
    every_two_weeks.week_start = Weekday::Sunday;
    every_two_weeks.end = End::Count(10);

    let mut last_friday = Rule::new(Frequency::Monthly);
    last_friday.by_day = vec![WeekdayNum::nth(-1, Weekday::Friday)];
    last_friday.end = End::Until(Until::Day(date(2027, 12, 31)));

    let mut last_workday = Rule::new(Frequency::Monthly);
    last_workday.by_day = [Weekday::Monday, Weekday::Tuesday, Weekday::Friday]
        .map(WeekdayNum::every)
        .to_vec();
    last_workday.by_set_pos = vec![-1, 1];
    last_workday.end = End::Until(Until::Utc(utc(2030, 1, 1, 0, 0)));

    let mut yearly = Rule::new(Frequency::Yearly);
    yearly.by_month = vec![6, 12];
    yearly.by_month_day = vec![3, -1];
    yearly.by_day = vec![WeekdayNum::nth(2, Weekday::Tuesday)];
    yearly.end = End::Until(Until::Local(at(2031, 6, 3, 12, 0)));

    let mut never_again = Rule::new(Frequency::Daily);
    never_again.end = End::Count(0);

    vec![
        Rule::new(Frequency::Daily),
        Rule::new(Frequency::Weekly),
        Rule::new(Frequency::Monthly),
        Rule::new(Frequency::Yearly),
        every_two_weeks,
        last_friday,
        last_workday,
        yearly,
        never_again,
    ]
}

#[test]
fn repeat_rules_come_back() {
    let events: Vec<Event> = rules()
        .into_iter()
        .enumerate()
        .map(|(number, rule)| {
            let mut event = timed(&format!("rule-{number}"), "Herhaling");
            event.recurrence.rule = Some(rule);
            event
        })
        .collect();
    assert_round_trips(&events);
}

#[test]
fn extra_and_excluded_dates_come_back_in_order() {
    let mut event = timed("dates", "Les");
    let mut rule = Rule::new(Frequency::Weekly);
    rule.end = End::Count(20);
    event.recurrence = Recurrence {
        rule: Some(rule),
        extra: vec![
            When::Time(zoned(at(2026, 4, 1, 12, 0), BRUSSELS)),
            When::Day(date(2026, 4, 2)),
            When::Time(ZonedTime {
                local: at(2026, 4, 3, 10, 0),
                zone: ZoneRef::Utc,
            }),
        ],
        excluded: vec![
            When::Time(zoned(at(2026, 3, 12, 12, 0), BRUSSELS)),
            When::Time(zoned(at(2026, 3, 19, 6, 0), NEW_YORK)),
            When::Time(ZonedTime {
                local: at(2026, 3, 26, 12, 0),
                zone: ZoneRef::Floating,
            }),
        ],
    };
    let mut moved = timed("dates", "Les, verplaatst");
    moved.recurrence_id = Some(When::Time(zoned(at(2026, 3, 26, 12, 0), BRUSSELS)));
    moved.sequence = 3;
    let mut moved_day = Event::new(
        "days".to_owned(),
        "Uitstap".to_owned(),
        EventTime::AllDay {
            start: date(2026, 5, 2),
            end: date(2026, 5, 3),
        },
    );
    moved_day.recurrence_id = Some(When::Day(date(2026, 5, 1)));
    assert_round_trips(&[event, moved, moved_day]);
}

#[test]
fn status_and_reminders_come_back() {
    let mut tentative = timed("tentative", "Misschien");
    tentative.status = Status::Tentative;
    tentative.transparent = true;
    tentative.sequence = u32::MAX;
    let mut cancelled = timed("cancelled", "Afgelast");
    cancelled.status = Status::Cancelled;
    let mut reminded = timed("reminded", "Niet vergeten; echt niet");
    reminded.reminders = vec![
        Reminder::before_start(Span::minutes(15)),
        Reminder::before_start(Span::seconds(0)),
        Reminder::before_start(Span::days(1)),
        Reminder::before_start(Span::weeks(2)),
        Reminder::Relative {
            offset: Span::seconds(90_061),
            from_end: false,
        },
        Reminder::Relative {
            offset: Span::minutes(-5),
            from_end: true,
        },
        Reminder::Relative {
            offset: Span::minutes(10),
            from_end: true,
        },
        Reminder::At(utc(2026, 3, 5, 8, 30)),
    ];
    assert_round_trips(&[tentative, cancelled, reminded]);
}

#[test]
fn a_feed_that_was_read_is_written_the_same_twice() {
    let read = events(
        "BEGIN:VEVENT\nUID:a\nDTSTART;TZID=Europe/Brussels:20260305T120000\n\
         DURATION:PT45M\nSUMMARY:Lunch\\, met Sam\nRRULE:FREQ=WEEKLY;BYDAY=TH;COUNT=4\n\
         EXDATE;TZID=Europe/Brussels:20260312T120000,20260319T120000\n\
         BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT10M\nEND:VALARM\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:b\nDTSTART;VALUE=DATE:20260603\nSUMMARY:Verjaardag Mila\n\
         RRULE:FREQ=YEARLY\nTRANSP:TRANSPARENT\nEND:VEVENT",
    );
    assert_eq!(read.len(), 2);
    assert_round_trips(&read);
    let once = write(&read, Some("Thuis"), stamp());
    let twice = write(&round_trip(&read), Some("Thuis"), stamp());
    assert_eq!(once, twice);
}

#[test]
fn the_name_of_the_calendar_comes_back() {
    for name in ["Thuis", "Werk; team, 2026", "caf\u{e9}\\bar"] {
        let written = write(&[], Some(name), stamp());
        let feed = ical::parse(written.as_bytes()).unwrap();
        assert_eq!(feed.name.as_deref(), Some(name));
        assert!(feed.events.is_empty());
    }
    for no_name in [None, Some(""), Some("  ")] {
        let written = write(&[], no_name, stamp());
        assert!(!written.contains("X-WR-CALNAME"));
        let feed = ical::parse(written.as_bytes()).unwrap();
        assert_eq!(feed.name, None);
    }
}

#[test]
fn many_events_come_back_in_the_order_they_were_given() {
    let events: Vec<Event> = (0..500)
        .map(|number| timed(&format!("event-{number}"), &format!("Afspraak {number}")))
        .collect();
    let back = round_trip(&events);
    assert!(back == events);
}
