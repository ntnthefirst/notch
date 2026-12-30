use super::*;
use crate::calendar::agenda::Source;
use crate::calendar::event::Event;
use crate::calendar::testing::{BRUSSELS, date, events, utc, zones};

/// A stand-up with a reminder a quarter before, a lunch with two, and a
/// day out with one the evening before. Times are in UTC.
const DAY: &str = "\
BEGIN:VEVENT\nUID:standup\nSUMMARY:Standup\nDTSTART:20260305T090000Z\nDURATION:PT30M\n\
BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT15M\nEND:VALARM\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:lunch\nSUMMARY:Lunch\nDTSTART:20260305T110000Z\nDTEND:20260305T120000Z\n\
BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT10M\nEND:VALARM\n\
BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT1H\nEND:VALARM\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:trip\nSUMMARY:Uitstap\nDTSTART;VALUE=DATE:20260306\n\
BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT6H\nEND:VALARM\nEND:VEVENT";

fn own(events: &[Event]) -> Source<'_> {
    Source {
        calendar: CalendarId::Own,
        colour: 0,
        events,
        zones: None,
    }
}

/// Runs `check` on the agenda of four days from 4 March 2026 for a viewer
/// in Brussels, with the given events as the user's own.
fn with_agenda(lines: &str, check: impl FnOnce(&Agenda<'_>)) {
    let events = events(lines);
    let sources = [own(&events)];
    check(&Agenda::build(
        &sources,
        &zones(),
        BRUSSELS,
        date(2026, 3, 4),
        4,
    ));
}

fn on_the_5th(hour: u8, minute: u8) -> Timestamp {
    utc(2026, 3, 5, hour, minute)
}

fn titles<'a>(reading: &Reading<'_, 'a>) -> Vec<&'a str> {
    let due = reading.due.iter();
    due.map(|pending| pending.entry.event.summary.as_str())
        .collect()
}

#[test]
fn nothing_is_due_before_its_time_and_the_timer_is_for_the_first() {
    with_agenda(DAY, |agenda| {
        let reading = read(agenda, &Shown::new(), on_the_5th(8, 0));
        assert!(reading.due.is_empty());
        assert_eq!(reading.wake, Some(on_the_5th(8, 45)));
        let reading = read(agenda, &Shown::new(), on_the_5th(8, 44));
        assert!(reading.due.is_empty());
        assert_eq!(reading.wake, Some(on_the_5th(8, 45)));
    });
}

#[test]
fn a_reminder_is_handed_out_until_it_is_marked_as_shown() {
    with_agenda(DAY, |agenda| {
        let mut shown = Shown::new();
        let reading = read(agenda, &shown, on_the_5th(8, 45));
        assert_eq!(titles(&reading), ["Standup"]);
        assert_eq!(reading.due[0].at, on_the_5th(8, 45));
        assert_eq!(reading.wake, Some(on_the_5th(10, 0)));
        assert_eq!(
            titles(&read(agenda, &shown, on_the_5th(8, 46))),
            ["Standup"]
        );

        shown.mark(reading.due[0].id.clone());
        let reading = read(agenda, &shown, on_the_5th(8, 46));
        assert!(reading.due.is_empty());
        assert_eq!(reading.wake, Some(on_the_5th(10, 0)));
    });
}

#[test]
fn every_reminder_of_an_event_comes_by_in_the_order_it_is_due() {
    with_agenda(DAY, |agenda| {
        let mut shown = Shown::new();
        let mut seen = Vec::new();
        let mut now = on_the_5th(0, 0);
        // Follow the timer through the day, as the caller would.
        while let Some(wake) = read(agenda, &shown, now).wake {
            now = wake;
            for pending in read(agenda, &shown, now).due {
                seen.push((pending.entry.event.summary.clone(), pending.at));
                shown.mark(pending.id);
            }
        }
        let expected = [
            ("Standup", on_the_5th(8, 45)),
            ("Lunch", on_the_5th(10, 0)),
            ("Lunch", on_the_5th(10, 50)),
            // The day out starts at midnight in Brussels: 23:00 in UTC.
            ("Uitstap", on_the_5th(17, 0)),
        ];
        let seen: Vec<(&str, Timestamp)> = seen
            .iter()
            .map(|(title, at)| (title.as_str(), *at))
            .collect();
        assert_eq!(seen, expected);
        assert_eq!(read(agenda, &shown, now).wake, None);
    });
}

#[test]
fn a_snoozed_reminder_comes_back_when_its_snooze_ends() {
    with_agenda(DAY, |agenda| {
        let mut shown = Shown::new();
        let first = read(agenda, &shown, on_the_5th(8, 45)).due.remove(0);
        shown.mark(first.id.clone());
        shown.snooze(first.id.clone(), on_the_5th(8, 55));

        let reading = read(agenda, &shown, on_the_5th(8, 50));
        assert!(reading.due.is_empty());
        assert_eq!(reading.wake, Some(on_the_5th(8, 55)));

        let reading = read(agenda, &shown, on_the_5th(8, 55));
        assert_eq!(titles(&reading), ["Standup"]);
        assert_eq!(reading.due[0].at, on_the_5th(8, 55));
        assert_eq!(reading.due[0].id, first.id);

        // Snoozed again, further.
        shown.snooze(first.id.clone(), on_the_5th(9, 5));
        assert!(read(agenda, &shown, on_the_5th(9, 0)).due.is_empty());
        assert_eq!(titles(&read(agenda, &shown, on_the_5th(9, 5))), ["Standup"]);

        // Shown at last: it stays away.
        shown.mark(first.id);
        let reading = read(agenda, &shown, on_the_5th(9, 6));
        assert!(reading.due.is_empty());
        assert_eq!(reading.wake, Some(on_the_5th(10, 0)));
    });
}

#[test]
fn a_missed_reminder_is_shown_while_it_is_of_use() {
    with_agenda(DAY, |agenda| {
        let shown = Shown::new();
        // The PC wakes up during the stand-up.
        assert_eq!(
            titles(&read(agenda, &shown, on_the_5th(9, 29))),
            ["Standup"]
        );
        // And after it: too late.
        assert!(read(agenda, &shown, on_the_5th(9, 30)).due.is_empty());
        // During lunch both of its reminders were missed.
        assert_eq!(
            titles(&read(agenda, &shown, on_the_5th(11, 30))),
            ["Lunch", "Lunch"]
        );
    });
    // A moment rather than a meeting: of use for a few minutes.
    let moment = "BEGIN:VEVENT\nUID:m\nSUMMARY:Oven uit\nDTSTART:20260305T090000Z\n\
                  BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:PT0S\nEND:VALARM\nEND:VEVENT";
    with_agenda(moment, |agenda| {
        let shown = Shown::new();
        let grace = REMINDER_GRACE_MINUTES as u8;
        assert_eq!(
            titles(&read(agenda, &shown, on_the_5th(9, 0))),
            ["Oven uit"]
        );
        assert_eq!(
            titles(&read(agenda, &shown, on_the_5th(9, grace - 1))),
            ["Oven uit"]
        );
        assert!(read(agenda, &shown, on_the_5th(9, grace)).due.is_empty());
    });
}

#[test]
fn a_reminder_that_is_too_old_is_never_shown() {
    // Three days of fair, with a reminder when it opens.
    let fair = "BEGIN:VEVENT\nUID:f\nSUMMARY:Kermis\nDTSTART:20260304T080000Z\n\
                DTEND:20260307T080000Z\n\
                BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:PT0S\nEND:VALARM\nEND:VEVENT";
    with_agenda(fair, |agenda| {
        let mut shown = Shown::new();
        let opened = utc(2026, 3, 4, 8, 0);
        let last = opened.plus(Span::hours(REMINDER_LOOKBACK_HOURS));
        assert_eq!(titles(&read(agenda, &shown, last)), ["Kermis"]);
        assert!(
            read(agenda, &shown, last.plus(Span::seconds(1)))
                .due
                .is_empty()
        );

        // Forgetting old marks cannot bring a reminder back.
        let id = read(agenda, &shown, last).due.remove(0).id;
        shown.mark(id.clone());
        shown.tidy(last);
        assert_eq!(shown.shown.len(), 1);
        assert!(read(agenda, &shown, last).due.is_empty());
        let past = last.plus(Span::seconds(1));
        shown.snooze(id, opened);
        shown.tidy(past);
        assert_eq!(shown, Shown::new());
        assert!(read(agenda, &shown, past).due.is_empty());
    });
}

#[test]
fn every_occurrence_and_every_calendar_has_reminders_of_its_own() {
    let daily = "BEGIN:VEVENT\nUID:d\nSUMMARY:Pil\nDTSTART:20260304T070000Z\nRRULE:FREQ=DAILY\n\
                 BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:PT0S\nEND:VALARM\nEND:VEVENT";
    let events = events(daily);
    let subscribed = Source {
        calendar: CalendarId::Subscribed(4),
        ..own(&events)
    };
    let sources = [own(&events), subscribed];
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2026, 3, 4), 4);
    let mut shown = Shown::new();

    let today = read(&agenda, &shown, utc(2026, 3, 4, 7, 0));
    assert_eq!(today.due.len(), 2);
    assert_ne!(today.due[0].id, today.due[1].id);
    assert_eq!(today.wake, Some(utc(2026, 3, 5, 7, 0)));
    shown.mark(today.due[0].id.clone());
    let left = read(&agenda, &shown, utc(2026, 3, 4, 7, 1));
    assert_eq!(left.due.len(), 1);
    assert_eq!(left.due[0].id, today.due[1].id);
    shown.mark(today.due[1].id.clone());

    // Tomorrow's are new.
    let tomorrow = read(&agenda, &shown, utc(2026, 3, 5, 7, 0));
    assert_eq!(tomorrow.due.len(), 2);
    assert!(
        tomorrow
            .due
            .iter()
            .all(|pending| !shown.shown.contains(&pending.id))
    );
}

#[test]
fn the_marks_stay_within_bounds() {
    let id = |minute: i64| ReminderId {
        calendar: CalendarId::Own,
        uid: "e".to_owned(),
        start: Timestamp::from_unix_seconds(0),
        due: Timestamp::from_unix_seconds(minute * 60),
    };
    let mut shown = Shown::new();
    let many = MAX_REMINDER_MARKS as i64 + 10;
    for minute in 0..many {
        shown.mark(id(minute));
        shown.snooze(id(minute), Timestamp::from_unix_seconds(0));
    }
    assert_eq!(shown.shown.len(), MAX_REMINDER_MARKS);
    assert_eq!(shown.snoozed.len(), MAX_REMINDER_MARKS);
    // The newest marks are the ones that are kept.
    assert!(shown.shown.contains(&id(many - 1)));
    assert!(!shown.shown.contains(&id(0)));
    // A snooze that is there can still be moved.
    shown.snooze(id(0), Timestamp::from_unix_seconds(60));
    assert_eq!(
        shown.snoozed.get(&id(0)),
        Some(&Timestamp::from_unix_seconds(60))
    );
}

#[test]
fn what_identifies_an_event_stays_out_of_debug_output() {
    let lines = DAY.replace("UID:standup", "UID:secret-identifier");
    with_agenda(&lines, |agenda| {
        let reading = read(agenda, &Shown::new(), on_the_5th(8, 45));
        let shown = format!("{reading:?}");
        assert!(!shown.contains("secret-identifier"), "{shown}");
        assert!(!shown.contains("Standup"), "{shown}");
    });
}
