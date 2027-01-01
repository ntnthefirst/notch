//! The calendars with everything around them made up: a folder of their
//! own, a network that is a script, and a clock that stands still.

mod accounts;
#[cfg(feature = "dev")]
mod page;
mod subscribed;

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use super::*;
use crate::calendar::date::Span;
use crate::calendar::entry;
use crate::calendar::event::Reminder;
use crate::calendar::limits::MAX_FEED_BYTES;
use crate::calendar::testing::{BRUSSELS, NEW_YORK, utc, zones};
use crate::net::testing::{FakeFetcher, ok};
use crate::pages::CalendarState;
use crate::pages::calendar::{CalendarEffect, Notice, Uid};
use crate::platform::protect::SecretLink;
use crate::storage::testing::TestDir;

/// Long enough for a thread to get its turn on a busy machine; a test
/// that passes never waits this long.
const PATIENCE: Duration = Duration::from_secs(60);
const LINK: &str = "https://calendar.example.com/private-secret/basic.ics";
/// A calendar with one meeting, at ten in Brussels.
const FEED: &str = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:Werk\r\nBEGIN:VEVENT\r\n\
    UID:overleg\r\nDTSTART:20260304T090000Z\r\nDTEND:20260304T100000Z\r\n\
    SUMMARY:Weekoverleg\r\nLOCATION:https://meet.google.com/abc-defg-hij\r\n\
    END:VEVENT\r\nEND:VCALENDAR\r\n";

struct Fixture {
    calendars: Calendars,
    network: FakeFetcher,
    woken: Receiver<()>,
    now: Timestamp,
    /// Whether the calendar page is on screen.
    wanted: bool,
    dir: TestDir,
}

impl Fixture {
    /// Nine in the morning in Brussels, with nothing on disk.
    fn new(label: &str) -> Self {
        Self::on(TestDir::new(label), FakeFetcher::default())
    }

    fn on(dir: TestDir, network: FakeFetcher) -> Self {
        let now = utc(2026, 3, 4, 8, 0);
        let (send, woken) = channel();
        // The test owns the other end: a wake after it ended is nothing.
        let send = std::sync::Mutex::new(send);
        let notify = move || {
            let _ = send.lock().unwrap().send(());
        };
        let parts = Parts {
            dir: dir.data_dir(),
            network: Arc::new(network.clone()),
            zones: Arc::new(zones()),
            zone: BRUSSELS.to_owned(),
            order: DateOrder::DayMonthYear,
            lang: Lang::Nl,
            notify: Arc::new(notify),
        };
        let mut fixture = Self {
            calendars: Calendars::start(parts, wall(now)).unwrap(),
            network,
            woken,
            now,
            wanted: false,
            dir,
        };
        fixture.settle();
        fixture
    }

    fn tick(&mut self) -> Ticked {
        self.calendars.tick(wall(self.now), self.wanted, false)
    }

    /// What the run loop does until nothing is under way.
    fn settle(&mut self) -> Ticked {
        loop {
            let ticked = self.tick();
            if !self.is_busy() {
                return ticked;
            }
            self.woken.recv_timeout(PATIENCE).unwrap();
        }
    }

    fn is_busy(&self) -> bool {
        let calendars = &self.calendars;
        let is_fetching = |id: u32| {
            let feeds = calendars.feeds.as_ref();
            let state = feeds.and_then(|feeds| feeds.state(id));
            state.is_some_and(|state| state.busy)
        };
        !calendars.is_loaded
            || calendars.asked.is_some()
            || calendars.links.iter().any(|(id, _)| is_fetching(id))
    }

    fn take(&mut self, effect: CalendarEffect) -> Asked {
        let asked = self.calendars.take(effect, wall(self.now));
        self.settle();
        asked
    }

    /// Adds what a line that is typed says.
    fn add(&mut self, line: &str) {
        let context = entry::Context {
            now: wall(self.now).local,
            zone: ZoneRef::Named(BRUSSELS.to_owned()),
            order: DateOrder::DayMonthYear,
        };
        let draft = entry::read(line, &context).draft;
        self.take(CalendarEffect::Add(Box::new(draft)));
    }

    fn subscribe(&mut self) -> u32 {
        let link = SecretLink::new(LINK).unwrap();
        let id = self.calendars.subscribe("", 3, link).unwrap();
        self.settle();
        id
    }

    /// The titles the pages are lent, in order.
    fn titles(&self) -> Vec<String> {
        let lent = self.calendars.lend();
        let agenda = lent.planner().unwrap().agenda;
        let entries = agenda.entries().iter();
        entries.map(|entry| entry.event.summary.clone()).collect()
    }

    fn uid(&self) -> Uid {
        self.calendars.store.own_events()[0].uid.as_str().into()
    }

    fn notice(&self) -> Option<Notice<'_>> {
        self.calendars.notice()
    }

    /// Stops the calendars, and starts them again on what they left.
    fn restart(self) -> Self {
        self.calendars.finish();
        Self::on(self.dir, self.network)
    }
}

fn wall(now: Timestamp) -> Wall {
    let zones = zones();
    let clock = Clock::new(&zones, BRUSSELS);
    Wall {
        unix_ms: now.unix_seconds().unsigned_abs() * 1_000,
        local: clock.local(now),
    }
}

#[test]
fn until_the_files_are_read_the_calendars_load_and_nothing_is_changed() {
    let dir = TestDir::new("calendars-loading");
    let parts = Parts {
        dir: dir.data_dir(),
        network: Arc::new(FakeFetcher::default()),
        zones: Arc::new(zones()),
        zone: BRUSSELS.to_owned(),
        order: DateOrder::DayMonthYear,
        lang: Lang::Nl,
        notify: Arc::new(|| {}),
    };
    let now = utc(2026, 3, 4, 8, 0);
    let mut calendars = Calendars::start(parts, wall(now)).unwrap();
    assert!(calendars.lend().planner().is_none());
    assert!(matches!(calendars.lend().state(), CalendarState::Loading));
    calendars.take(CalendarEffect::Delete("iets".into()), wall(now));
    assert!(matches!(calendars.notice(), Some(Notice::Trouble(_))));
    calendars.finish();
}

#[test]
fn an_event_is_kept_shown_and_there_again_after_a_restart() {
    let mut fixture = Fixture::new("calendars-own");
    assert!(matches!(
        fixture.calendars.lend().state(),
        CalendarState::None
    ));
    fixture.add("morgen 14u30 tandarts");
    assert_eq!(fixture.titles(), ["tandarts"]);
    let fixture = fixture.restart();
    assert_eq!(fixture.titles(), ["tandarts"]);
    let lent = fixture.calendars.lend();
    assert!(matches!(
        lent.state(),
        CalendarState::Ready { failure: None, .. }
    ));
}

#[test]
fn what_was_deleted_can_be_put_back_for_a_moment() {
    let mut fixture = Fixture::new("calendars-undo");
    fixture.add("elke donderdag 18u30 zwemmen");
    let all = fixture.titles();
    assert!(all.len() > 1);
    let uid = fixture.uid();
    fixture.take(CalendarEffect::Delete(uid));
    assert!(fixture.titles().is_empty());
    assert_eq!(fixture.notice(), Some(Notice::Deleted("zwemmen")));
    fixture.take(CalendarEffect::Undo);
    assert_eq!(fixture.titles(), all);
    assert_eq!(fixture.notice(), None);

    // One of its times goes the same way.
    let lent = fixture.calendars.lend();
    let first = lent.planner().unwrap().agenda.entries()[0].start;
    let start = crate::calendar::event::When::Time(crate::calendar::event::ZonedTime {
        local: first.utc(),
        zone: ZoneRef::Utc,
    });
    let uid = fixture.uid();
    fixture.take(CalendarEffect::Skip(uid, start));
    assert_eq!(fixture.titles().len(), all.len() - 1);
    fixture.take(CalendarEffect::Undo);
    assert_eq!(fixture.titles(), all);
}

#[test]
fn the_way_back_goes_away_by_itself() {
    let mut fixture = Fixture::new("calendars-undo-ends");
    fixture.add("morgen 14u30 tandarts");
    let uid = fixture.uid();
    fixture.take(CalendarEffect::Delete(uid));
    // The run loop is told when to come back for it.
    let wake = fixture.tick().wake.unwrap();
    assert!(wake <= fixture.now.plus(Span::seconds(15)));
    fixture.now = wake;
    assert!(fixture.tick().changed);
    assert_eq!(fixture.notice(), None);
    fixture.take(CalendarEffect::Undo);
    assert!(fixture.titles().is_empty());
}

#[test]
fn a_change_that_cannot_be_made_is_told_and_nothing_else_changes() {
    let mut fixture = Fixture::new("calendars-trouble");
    fixture.add("morgen 14u30 tandarts");
    fixture.take(CalendarEffect::Delete("onbekend".into()));
    assert!(matches!(fixture.notice(), Some(Notice::Trouble(_))));
    assert_eq!(fixture.titles(), ["tandarts"]);
}

#[test]
fn a_file_that_cannot_be_read_is_never_written_over() {
    let dir = TestDir::new("calendars-locked");
    // A folder where the file should be: it is there, and opens for
    // nobody.
    let file = dir.data_dir().root().join("calendar/own.ics");
    std::fs::create_dir_all(&file).unwrap();
    let mut fixture = Fixture::on(dir, FakeFetcher::default());
    assert!(matches!(fixture.notice(), Some(Notice::Trouble(_))));
    fixture.add("morgen 14u30 tandarts");
    assert!(fixture.titles().is_empty());
    assert!(matches!(fixture.notice(), Some(Notice::Trouble(_))));
    assert!(file.is_dir());
}

#[test]
fn a_reminder_is_due_once_and_can_be_put_off() {
    let mut fixture = Fixture::new("calendars-reminder");
    fixture.add("vandaag 9u30 tandarts");
    let uid = fixture.uid();
    let reminder = Reminder::before_start(Span::minutes(10));
    fixture.take(CalendarEffect::Remind(uid, Some(reminder)));
    let wake = fixture.tick().wake.unwrap();
    // Ten minutes before half past nine.
    assert_eq!(wake, utc(2026, 3, 4, 8, 20));
    assert!(fixture.calendars.due(fixture.now).is_empty());
    fixture.now = wake;
    let due = fixture.calendars.due(wake);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].title, "tandarts");
    assert!(!format!("{due:?}").contains("tandarts"));
    let later = wake.plus(Span::minutes(5));
    fixture.take(CalendarEffect::Snooze(due[0].id.clone()));
    assert!(fixture.calendars.due(wake).is_empty());
    assert_eq!(fixture.tick().wake, Some(later));
    let due = fixture.calendars.due(later);
    fixture.take(CalendarEffect::Seen(due[0].id.clone()));
    assert!(fixture.calendars.due(later).is_empty());
}

#[test]
fn the_days_around_the_one_that_is_looked_at_are_made_ready() {
    let mut fixture = Fixture::new("calendars-look");
    fixture.add("elke donderdag 18u30 zwemmen");
    let far = Date::new(2031, 7, 1).unwrap();
    let covers = |fixture: &Fixture, day: Date| {
        let lent = fixture.calendars.lend();
        let agenda = lent.planner().unwrap().agenda;
        let index = day.days_since(agenda.first_day());
        usize::try_from(index).is_ok_and(|index| index < agenda.day_count())
    };
    fixture.wanted = true;
    fixture.settle();
    assert!(covers(
        &fixture,
        wall(fixture.now).local.date().add_days(150)
    ));
    assert!(!covers(&fixture, far));
    fixture.take(CalendarEffect::Look(far));
    assert!(covers(&fixture, far.add_days(-100)) && covers(&fixture, far.add_days(100)));
    // Once the page is gone, so are its months.
    fixture.wanted = false;
    fixture.settle();
    assert!(!covers(&fixture, far));
    assert!(fixture.calendars.plans.as_ref().unwrap().far.is_none());
}

#[test]
fn another_zone_moves_the_day_and_a_new_day_is_planned_at_midnight() {
    let mut fixture = Fixture::new("calendars-zone");
    let midnight = fixture.tick().wake.unwrap();
    assert_eq!(midnight, utc(2026, 3, 4, 23, 0));
    let zone = NEW_YORK.to_owned();
    fixture.calendars.move_to(zone, DateOrder::MonthDayYear);
    fixture.settle();
    assert_eq!(fixture.tick().wake, Some(utc(2026, 3, 5, 5, 0)));
    let lent = fixture.calendars.lend();
    assert_eq!(lent.planner().unwrap().order, DateOrder::MonthDayYear);
}
