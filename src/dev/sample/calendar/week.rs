//! What is in the week: the lines the viewer typed and the events of work.

use super::super::{Moment, Words};
use crate::calendar::date::{Span, Weekday};
use crate::calendar::event::{Event, EventTime, Reminder};
use crate::calendar::rrule::{Frequency, Rule, WeekdayNum};
use crate::strings::Lang;

/// The name of the calendar that was added by its link.
pub(super) const WORK: Words = Words::new("Werk", "Work");

/// The meeting link of the event that is about to start. The address is
/// one the calendar knows as a meeting, on a name that leads nowhere.
pub const JOIN_LINK: &str = "https://example.zoom.us/my/zeewind";

/// A line as it is typed into the calendar, with the day and the time it
/// must be read as. No time means the whole day.
pub struct Line {
    pub text: Words,
    pub day: Weekday,
    pub start: Option<(u8, u8)>,
}

const fn line(nl: &'static str, en: &'static str, day: Weekday, start: Option<(u8, u8)>) -> Line {
    Line {
        text: Words::new(nl, en),
        day,
        start,
    }
}

/// The viewer's own events. The first one is going on at the moment.
pub const LINES: &[Line] = &[
    line(
        "vandaag van 10u30 tot 11u30 schrijven aan het verslag",
        "today 10:30am to 11:30am writing the report",
        Weekday::Tuesday,
        Some((10, 30)),
    ),
    line(
        "vandaag 12u30 lunch met Sanne",
        "today 12:30pm lunch with Sanne",
        Weekday::Tuesday,
        Some((12, 30)),
    ),
    line(
        "morgen 14u30 tandarts",
        "dentist tomorrow 2:30pm",
        Weekday::Wednesday,
        Some((14, 30)),
    ),
    line(
        "elke donderdag 18u30 zwemmen",
        "every thursday 6:30pm swimming",
        Weekday::Thursday,
        Some((18, 30)),
    ),
    line(
        "vrijdag 17u borrel met het team",
        "friday 5pm drinks with the team",
        Weekday::Friday,
        Some((17, 0)),
    ),
    line(
        "verjaardag Mila 15 november",
        "Mila's birthday November 15",
        Weekday::Sunday,
        None,
    ),
];

/// An event of work that has a start and an end on one day.
struct Planned {
    id: &'static str,
    title: Words,
    place: Words,
    day: Weekday,
    from: (u8, u8),
    to: (u8, u8),
}

const fn planned(
    id: &'static str,
    title: Words,
    place: Words,
    day: Weekday,
    from: (u8, u8),
    to: (u8, u8),
) -> Planned {
    Planned {
        id,
        title,
        place,
        day,
        from,
        to,
    }
}

const NOWHERE: Words = Words::same("");
const ONLINE: Words = Words::same("Online");
const ROOM: Words = Words::new("Zaal 2.14", "Room 2.14");

const ORDINARY: &[Planned] = &[
    planned(
        "planning",
        Words::new("Sprintplanning", "Sprint planning"),
        ROOM,
        Weekday::Monday,
        (13, 30),
        (14, 30),
    ),
    planned(
        "workshop",
        Words::new("Workshop toegankelijkheid", "Accessibility workshop"),
        ROOM,
        Weekday::Wednesday,
        (10, 0),
        (11, 30),
    ),
    planned(
        "client",
        Words::new("Klantgesprek Kompas", "Client call Kompas"),
        ONLINE,
        Weekday::Thursday,
        (13, 0),
        (14, 0),
    ),
    planned(
        "demo",
        Words::new("Demo Zeewind", "Zeewind demo"),
        ROOM,
        Weekday::Friday,
        (15, 0),
        (15, 45),
    ),
];

/// What a full Tuesday adds: events that overlap, and titles that do not
/// fit on a line.
const CROWDED: &[Planned] = &[
    planned(
        "mail",
        Words::new("Mail bijwerken", "Catch up on mail"),
        NOWHERE,
        Weekday::Tuesday,
        (8, 30),
        (9, 0),
    ),
    planned(
        "review",
        Words::new(
            "Review van het ontwerp voor het nieuwe instelscherm, met alle \
             opmerkingen uit de vorige ronde en de open punten van vorige week",
            "Review of the design for the new settings screen, with all the \
             comments from the previous round and the open points of last week",
        ),
        ONLINE,
        Weekday::Tuesday,
        (10, 45),
        (11, 15),
    ),
    planned(
        "budget",
        Words::new("Begroting volgend kwartaal", "Budget for next quarter"),
        ROOM,
        Weekday::Tuesday,
        (11, 30),
        (12, 45),
    ),
    planned(
        "intake",
        Words::new(
            "Kennismaking met de nieuwe stagiair en rondleiding door het gebouw",
            "Meeting the new intern and a tour of the building",
        ),
        Words::new("Receptie, begane grond", "Reception, ground floor"),
        Weekday::Tuesday,
        (13, 30),
        (14, 15),
    ),
    planned(
        "testing",
        Words::new("Testronde Zeewind", "Zeewind test round"),
        ROOM,
        Weekday::Tuesday,
        (14, 0),
        (15, 30),
    ),
    planned(
        "retro",
        Words::new("Terugblik sprint 22", "Sprint 22 retrospective"),
        ROOM,
        Weekday::Tuesday,
        (15, 30),
        (16, 30),
    ),
    planned(
        "handover",
        Words::new("Overdracht aan Daan", "Handover to Daan"),
        ONLINE,
        Weekday::Tuesday,
        (16, 30),
        (17, 0),
    ),
    planned(
        "course",
        Words::new(
            "Avondcursus Spaans, les 7: de verleden tijd",
            "Evening course Spanish, lesson 7: the past tense",
        ),
        Words::new("Buurthuis De Linde", "Community centre De Linde"),
        Weekday::Tuesday,
        (19, 30),
        (21, 0),
    ),
];

/// How long before the meeting its reminder comes.
const REMINDER_LEAD: Span = Span::minutes(10);
/// The stand-up started this many weeks before the week of the moment, so
/// that it also shows how a repeating event crosses the change of clocks.
const STAND_UP_WEEKS_AGO: i64 = 9;
const DAYS_PER_WEEK: i64 = 7;
const WORKDAYS: [Weekday; 5] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];

fn event(id: &str, title: &str, time: EventTime) -> Event {
    Event::new(format!("{id}@example.com"), title.to_owned(), time)
}

fn timed(plan: &Planned, lang: Lang) -> Event {
    let time = EventTime::Timed {
        start: Moment::zoned(plan.day, plan.from.0, plan.from.1),
        end: Moment::zoned(plan.day, plan.to.0, plan.to.1),
    };
    let mut event = event(plan.id, plan.title.get(lang), time);
    event.location = plan.place.get(lang).to_owned();
    event
}

fn whole_days(id: &str, title: Words, lang: Lang, first: Weekday, days: i64) -> Event {
    let start = Moment::day(first);
    let end = start.add_days(days);
    event(id, title.get(lang), EventTime::AllDay { start, end })
}

/// Every working day at nine, since the end of summer.
fn stand_up() -> Event {
    let mut event = timed(
        &planned(
            "stand-up",
            Words::same("Stand-up"),
            ONLINE,
            Weekday::Monday,
            (9, 0),
            (9, 15),
        ),
        Lang::Nl,
    );
    if let EventTime::Timed { start, end } = &mut event.time {
        let back = Span::days(-STAND_UP_WEEKS_AGO * DAYS_PER_WEEK);
        start.local = start.local.plus(back);
        end.local = end.local.plus(back);
    }
    let mut rule = Rule::new(Frequency::Weekly);
    rule.by_day = WORKDAYS.map(WeekdayNum::every).to_vec();
    event.recurrence.rule = Some(rule);
    event
}

/// The meeting that starts within the hour and can be joined.
fn meeting(lang: Lang) -> Event {
    let title = Words::new("Overleg oplevering Zeewind", "Zeewind delivery meeting");
    let plan = planned(
        "delivery",
        title,
        ONLINE,
        Weekday::Tuesday,
        (11, 0),
        (11, 45),
    );
    let mut event = timed(&plan, lang);
    event.url = JOIN_LINK.to_owned();
    event.description = Words::new(
        "Met Sanne, Daan en Priya. Agenda: planning, testronde, open punten.",
        "With Sanne, Daan and Priya. Agenda: schedule, test round, open points.",
    )
    .get(lang)
    .to_owned();
    event.reminders = vec![Reminder::before_start(REMINDER_LEAD)];
    event
}

/// The events of the calendar of work, with a crowded Tuesday when asked.
pub(super) fn work(lang: Lang, crowded: bool) -> Vec<Event> {
    let office = Words::new("Kantoordag", "Office day");
    let days = Words::new("Ontwerpdagen in Utrecht", "Design days in Utrecht");
    let mut events = vec![
        stand_up(),
        meeting(lang),
        whole_days("office", office, lang, Weekday::Tuesday, 1),
        whole_days("design-days", days, lang, Weekday::Thursday, 2),
    ];
    events.extend(ORDINARY.iter().map(|plan| timed(plan, lang)));
    if crowded {
        events.extend(CROWDED.iter().map(|plan| timed(plan, lang)));
    }
    events
}
