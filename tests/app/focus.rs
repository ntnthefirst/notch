//! Focus sessions and the system view, from a press to the fakes.

use std::hash::{DefaultHasher, Hash, Hasher};

use notch::app::parts::Ask;
use notch::calendar::date::Span;
use notch::calendar::entry::{self, DateOrder};
use notch::calendar::event::{Reminder, ZoneRef};
use notch::opener::fake::Opened;
use notch::pages::Effect;
use notch::pages::calendar::{CalendarEffect, Uid};
use notch::pages::focus::{FocusEffect, ids};
use notch::panel::clock::Clock;
use notch::platform::service_window::{message, timer};
use notch::settings::focus::Length;
use notch::settings::general::Language;
use notch::settings::pages::Page;
use notch::sound::{Level, SoundError};
use notch::strings::Lang;
use notch::system::battery::Reading;
use notch::system::brightness::{Kind, Percent, Screen};
use notch::system::dimmer::fake::Call;
use notch::system::launcher::App as Installed;
use notch::ui::Id;

use crate::support::{App, on_a_hidden_desktop};

const SYSTEM: Id = Id::new("focus");
const SESSION: Id = Id::new("focus").child("session");
const MUTE: Id = Id::new("focus").child("levels").child("mute");
const MINUTE_MS: u64 = 60_000;
/// `PBT_APMPOWERSTATUSCHANGE`.
const POWER_CHANGED: usize = 0x000A;

impl App {
    fn in_session(&self) -> bool {
        self.look(|_, cx| cx.models.focus.is_some())
    }

    pub fn now_ms(&self) -> u64 {
        self.clock.now().millis()
    }

    /// Windows starts or stops saving the battery, and says so.
    fn save_battery(&self, on: bool) {
        self.fakes().meters.put_power(Ok(Reading {
            ac_line: 0,
            battery_flag: 0,
            percent: 15,
            status_flag: u8::from(on),
            seconds_left: u32::MAX,
        }));
        self.deliver(message::POWER, POWER_CHANGED, 0);
    }

    /// Lets time pass until the timer of the parts is due, and rings it.
    pub fn ring_at_most(&self, latest_ms: u64) {
        while let Some(due) = self.stage().timer().filter(|due| *due <= latest_ms) {
            self.clock.advance_ms(due.saturating_sub(self.now_ms()));
            self.deliver(message::TIMER, timer::PARTS, 0);
            if self.now_ms() >= latest_ms {
                break;
            }
        }
    }
}

#[test]
fn a_session_starts_with_the_chosen_length_and_stops_without_a_trace() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("focus-session");
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.focus.length = Length::Long;
        })));
        app.open(Page::Focus);
        assert_eq!(app.look(|_, cx| cx.models.focus_board.unwrap().length), 2);

        app.click(SESSION.child("start"));
        app.pass(200);
        let left = app.look(|_, cx| cx.models.focus.map(|s| s.remaining_ms(cx.now_ms())));
        assert!(left.unwrap() > 89 * MINUTE_MS);

        app.click(SESSION.child("stop"));
        app.pass(200);
        assert!(!app.in_session());
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn the_system_view_follows_the_volume_and_says_when_it_cannot() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("focus-system");
        let sound = app.fakes().sound.clone();
        sound.put_output(Some(Level {
            volume: 0.5,
            muted: false,
        }));
        app.open(Page::Focus);
        app.click(ids::SYSTEM_TAB);
        app.pass(500);

        app.until(|app| app.shows(MUTE));
        app.click(MUTE);
        assert!(sound.level().unwrap().muted);

        // The volume keys: heard of, not asked after.
        let frames = app.frames();
        sound.turn(Level {
            volume: 0.8,
            muted: false,
        });
        app.until(|app| app.frames() > frames);

        sound.fail_with(Some(SoundError::Output(1)));
        app.pass(200);
        app.click(MUTE);
        app.pass(200);
        assert!(app.shows(MUTE));

        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn battery_saver_is_followed() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("focus-saver");
        app.open(Page::Focus);
        let saver = |app: &App| app.look(|_, cx| cx.models.system.unwrap().saver);
        assert!(!saver(&app));
        app.save_battery(true);
        assert!(saver(&app));
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn battery_saver_keeps_the_calendars_from_being_fetched() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("focus-saver-calendar");
        let asked = || app.fakes().network.asked().len();
        drop(app.paste_a_calendar());
        // What the user adds is fetched, and again after a while.
        app.until(|app| asked() > 0 && app.stage().timer().is_some());
        app.save_battery(true);
        let before = asked();
        app.clock.advance_ms(24 * 60 * MINUTE_MS);
        let now = app.now_ms();
        app.ring_at_most(now);
        app.pass(1_000);
        assert_eq!(asked(), before);
        app.save_battery(false);
        app.until(|_| asked() > before);
    });
}

#[test]
fn a_reminder_waits_for_the_session_to_end() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("focus-reminder");
        app.open(Page::Calendar);
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        let context = entry::Context {
            now: app.look(|_, cx| cx.wall.local),
            zone: ZoneRef::Utc,
            order: DateOrder::DayMonthYear,
        };
        let draft = entry::read("vandaag 9u30 tandarts", &context).draft;
        let ask = |effect| app.stage().ask(Ask::Do(Effect::Calendar(effect)));
        ask(CalendarEffect::Add(Box::new(draft)));
        let uid = |app: &App| -> Option<Uid> {
            app.look(|_, cx| {
                let entry = cx.models.planner?.agenda.entries().first()?;
                Some(entry.event.uid.as_str().into())
            })
        };
        app.until(|app| uid(app).is_some());
        let before = Reminder::before_start(Span::minutes(10));
        ask(CalendarEffect::Remind(uid(&app).unwrap(), Some(before)));
        app.leave();

        // Twenty-five minutes from nine: the reminder falls within it.
        app.open(Page::Focus);
        app.click(SESSION.child("start"));
        app.pass(200);
        app.leave();
        let start = app.now_ms();
        let reminds = |app: &App| app.look(|_, cx| cx.models.reminder.is_some());
        app.until(|app| app.stage().timer().is_some());
        app.ring_at_most(start + 22 * MINUTE_MS);
        assert!(app.in_session());
        assert!(!reminds(&app));

        app.stage().ask(Ask::Do(Effect::Focus(FocusEffect::Stop)));
        assert!(reminds(&app), "shown at once, not at the next chance");
    });
}

#[test]
fn the_launcher_and_the_brightness_reach_windows() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("focus-launch");
        app.fakes().installed.put(Ok(vec![Installed {
            name: "Kladblok".to_owned(),
            id: "notepad".to_owned(),
        }]));
        app.fakes().dimmer.put(vec![Screen {
            kind: Kind::BuiltIn,
            name: String::new(),
            brightness: Ok(Percent::new(10)),
        }]);
        app.open(Page::Focus);
        app.click(ids::SYSTEM_TAB);
        let mut hasher = DefaultHasher::new();
        "notepad".to_owned().hash(&mut hasher);
        let row = SYSTEM.child("launcher").child("list").item(hasher.finish());
        let slider = SYSTEM.child("levels").child("screen").item(0);
        app.until(|app| app.shows(row) && app.shows(slider));
        app.pass(500);

        app.click(slider);
        app.until(|app| {
            let calls = app.fakes().dimmer.calls();
            calls.iter().any(|call| matches!(call, Call::Set(0, _)))
        });

        app.click(row);
        app.until(|app| !app.fakes().opener.opened().is_empty());
        let opened = app.fakes().opener.opened();
        assert_eq!(opened, [Opened::App("notepad".to_owned())]);
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn a_sentence_is_in_the_language_chosen_last() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("focus-language");
        let failure = SoundError::Output(1);
        app.fakes().sound.fail_with(Some(failure));
        for (chosen, lang) in [(Language::English, Lang::En), (Language::Dutch, Lang::Nl)] {
            app.stage().ask(Ask::Settings(Box::new(move |settings| {
                settings.general.language = chosen;
            })));
            app.open(Page::Focus);
            app.click(ids::SYSTEM_TAB);
            app.pass(500);
            let note = app.look(|_, cx| cx.models.system.unwrap().level_note.clone());
            assert_eq!(note, Some(failure.sentence(lang)));
            app.leave();
        }
    });
}
