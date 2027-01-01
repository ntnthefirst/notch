//! A reminder of the calendar, from its moment to the small notch.

use notch::app::parts::Ask;
use notch::calendar::date::{DateTime, Span};
use notch::calendar::entry::{self, DateOrder};
use notch::calendar::event::{Reminder, ZoneRef};

use notch::pages::Effect;
use notch::pages::calendar::{CalendarEffect, Uid};
use notch::platform::service_window::{message, timer};
use notch::platform::window;
use notch::reveal::State;
use notch::settings::pages::Page;
use notch::theme::small::REMINDER_MS;
use notch::ui::Id;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const SNOOZE: Id = Id::new("small-notch").child("snooze");
const MINUTE_MS: u64 = 60_000;

impl App {
    /// The app with one event in its calendar, at half past nine, and a
    /// reminder ten minutes ahead.
    fn with_a_reminder(test: &str) -> Self {
        let app = Self::with_pages(test);
        // The page opens once the calendars have been read.
        app.open(Page::Calendar);
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        let now = app.look(|_, cx| cx.wall.local);
        app.calendar(CalendarEffect::Add(Box::new(draft(now))));
        app.until(|app| app.uid().is_some());
        let before = Reminder::before_start(Span::minutes(10));
        app.calendar(CalendarEffect::Remind(app.uid().unwrap(), Some(before)));
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        app.leave();
        app.until(|app| {
            let due = app.stage().timer();
            due.is_some_and(|due| due <= app.clock_ms() + 20 * MINUTE_MS)
        });
        app
    }

    fn calendar(&self, effect: CalendarEffect) {
        self.stage().ask(Ask::Do(Effect::Calendar(effect)));
    }

    fn uid(&self) -> Option<Uid> {
        self.look(|_, cx| {
            let agenda = cx.models.planner?.agenda;
            let entry = agenda.entries().first()?;
            Some(entry.event.uid.as_str().into())
        })
    }

    fn clock_ms(&self) -> u64 {
        use notch::panel::clock::Clock;
        self.clock.now().millis()
    }

    /// Lets time pass until the timer of the parts is due, and rings it.
    fn ring(&self) {
        let due = self.stage().timer().unwrap();
        self.clock.advance_ms(due.saturating_sub(self.clock_ms()));
        self.deliver(message::TIMER, timer::PARTS, 0);
    }

    fn reminds(&self) -> bool {
        self.look(|_, cx| cx.models.reminder.is_some())
    }
}

fn draft(now: DateTime) -> notch::calendar::store::Draft {
    let context = entry::Context {
        now,
        zone: ZoneRef::Utc,
        order: DateOrder::DayMonthYear,
    };
    entry::read("vandaag 9u30 tandarts", &context).draft
}

#[test]
fn a_reminder_comes_by_itself_and_is_put_off() {
    on_a_hidden_desktop(|| {
        let app = App::with_a_reminder("snooze");
        assert!(!app.reminds());
        app.ring();
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Small);
        assert!(app.shows(SNOOZE));
        // The panel took nothing from whoever is at work.
        assert_eq!(app.stage().look_at(|host, _| host.is_held()), Some(false));

        app.click(SNOOZE);
        app.pass(5_000);
        assert_eq!(app.state(), State::Hidden);
        assert!(!window::is_visible(app.panel_window()));
        assert!(!app.reminds());
        // In five minutes it is back.
        let wait = app.stage().timer().unwrap() - app.clock_ms();
        assert!((4 * MINUTE_MS..=5 * MINUTE_MS).contains(&wait));
        app.ring();
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Small);
        assert!(app.reminds());
    });
}

#[test]
fn a_reminder_nobody_touches_leaves_by_itself() {
    on_a_hidden_desktop(|| {
        let app = App::with_a_reminder("leaves");
        app.ring();
        app.pass(SETTLE_MS);
        assert!(app.reminds());
        let wait = app.stage().timer().unwrap() - app.clock_ms();
        assert!(wait <= REMINDER_MS && wait > REMINDER_MS - 2 * SETTLE_MS);
        app.ring();
        app.pass(5_000);
        assert_eq!(app.state(), State::Hidden);
        assert!(!app.reminds());
    });
}

#[test]
fn during_full_screen_a_reminder_waits() {
    on_a_hidden_desktop(|| {
        let app = App::with_a_reminder("waits");
        app.running.panel().full_screen(true);
        app.ring();
        app.pass(SETTLE_MS);
        assert!(!app.reminds());
        assert!(!window::is_visible(app.panel_window()));
        app.running.panel().full_screen(false);
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Small);
        assert!(app.shows(SNOOZE));
    });
}

#[test]
fn a_reminder_and_a_question_take_turns() {
    on_a_hidden_desktop(|| {
        let app = App::with_a_reminder("turns");
        let due = app.stage().timer().unwrap();
        app.clock.advance_ms(due - app.clock_ms() - 3_000);
        app.put_a_question();
        app.pass(SETTLE_MS);
        let asks = |app: &App| app.look(|_, cx| cx.models.notice.is_some());
        assert!(asks(&app));
        app.ring_at_most(due);
        assert!(asks(&app) && !app.reminds());
        // The question has its time first.
        app.ring_at_most(due + 10_000);
        app.pass(SETTLE_MS);
        assert!(app.reminds() && !asks(&app));
        assert_eq!(app.state(), State::Small);
    });
}

#[test]
fn no_reminder_shows_while_they_or_the_calendar_page_are_off() {
    on_a_hidden_desktop(|| {
        let app = App::with_a_reminder("off");
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.calendar.reminders = false;
        })));
        app.ring();
        app.pass(SETTLE_MS);
        assert!(!app.reminds());
        assert!(!window::is_visible(app.panel_window()));
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.calendar.reminders = true;
            settings.pages.set_enabled(Page::Calendar, false);
        })));
        app.pass(SETTLE_MS);
        assert!(!app.reminds());
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.pages.set_enabled(Page::Calendar, true);
        })));
        app.pass(SETTLE_MS);
        assert!(app.reminds());
    });
}
