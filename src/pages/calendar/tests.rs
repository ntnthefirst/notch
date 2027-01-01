//! The calendar page as a whole, off screen: what its states show, how
//! the days move, and what it asks the app for.

mod events;
mod todos;

use super::*;
use crate::calendar::agenda::{CalendarId, Item, Phase};
use crate::calendar::sync::Failure;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::{Moment, State};
use crate::geometry::Point;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review::{self, review};
use crate::pages::scenes::world::minutes;
use crate::pages::{Effect, Input, Wheel};
use crate::strings::Lang;
use crate::theme::calendar_page::COLUMN;
use crate::theme::media::WHEEL_NOTCH;
use crate::ui::{Key, Role};

const STATES: &[review::State] = &[
    ("usual", World::new),
    ("to-dos", |lang| World::new(lang).with_todos()),
    ("nothing at all", World::quiet),
    ("before a meeting", World::before_meeting),
    ("long", World::long),
    ("loading", |lang| {
        World::quiet(lang).with_calendar(State::Waiting)
    }),
    ("failed", |lang| {
        World::new(lang).with_calendar(State::Failing)
    }),
    ("deleted", |lang| {
        let mut world = World::new(lang);
        world.notice = Some(Notice::Deleted("Boodschappen voor het weekend"));
        world
    }),
    ("trouble", |lang| {
        let mut world = World::new(lang);
        world.notice = Some(Notice::Trouble(Failure::Offline.sentence(lang)));
        world
    }),
];

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Calendar)
}

fn asked(effects: &[Effect]) -> Vec<CalendarEffect> {
    let own = effects.iter().filter_map(|effect| match effect {
        Effect::Calendar(asked) => Some(asked.clone()),
        _ => None,
    });
    own.collect()
}

fn today() -> Date {
    Moment::DATE
}

/// The day that is looked at, as the frame tells a screen reader.
fn chosen(bench: &Bench<'_>) -> Date {
    let mut days = (-400..=400).map(|by| today().add_days(by));
    let is_chosen = |day: &Date| {
        let id = sheet::day_id(*day);
        bench.has(id) && bench.element(id).selected
    };
    days.find(is_chosen).unwrap()
}

fn wheel(bench: &mut Bench<'_>, id: Id, notches: i32) -> Vec<Effect> {
    let at = bench.element(id).rect.center();
    let dy = -notches * WHEEL_NOTCH;
    let effects = bench.act(Input::Wheel(Wheel { at, dx: 0, dy }));
    bench.settle();
    effects
}

/// Scrolls the agenda until the middle of a row can be clicked.
fn bring_into_view(bench: &mut Bench<'_>, row: Id) {
    let list = bench.element(CALENDAR.child("agenda")).rect;
    for _ in 0..20 {
        let row = bench.element(row).rect.center().y;
        if row > list.top() && row < list.bottom() {
            return;
        }
        let notches = if row > list.top() { 1 } else { -1 };
        wheel(bench, CALENDAR.child("agenda"), notches);
    }
    panic!("the row never came into view");
}

fn own_event(bench: &Bench<'_>) -> Id {
    let now = bench.world.wall().instant();
    let agenda = bench.world.calendar.agenda();
    let items = agenda::items(&agenda, chosen(bench), bench.world.wall().local.date(), now);
    let is_own = |item: &Item<'_, '_>| item.entry.calendar == CalendarId::Own;
    agenda::event_id(items.iter().position(is_own).unwrap())
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Calendar, STATES);
}

#[test]
fn nothing_overlaps_with_the_month_open_and_a_line_typed() {
    let offscreen = Offscreen::new().unwrap();
    for lang in Lang::ALL {
        for text in review::TEXTS {
            for steps in 0..4 {
                let mut bench = open(&offscreen, World::long(lang));
                bench.host.set_text_scale(text);
                bench.settle();
                if steps & 1 != 0 {
                    bench.click(rail::TOGGLE);
                    bench.settle();
                }
                if steps & 2 != 0 {
                    bench.click(entry::FIELD);
                    bench.enter("morgen 14u30 tandarts");
                } else {
                    let first = own_event(&bench);
                    bring_into_view(&mut bench, first);
                    bench.click(first);
                }
                bench.settle();
                let at = format!("{lang:?}, text {text}, steps {steps}");
                review::check(&bench, PageId::Calendar, lang, &at);
            }
        }
    }
}

#[test]
fn a_page_at_rest_does_not_ask_for_frames() {
    let offscreen = Offscreen::new().unwrap();
    for (name, world) in STATES {
        // A spinner is the one thing that moves on a page at rest.
        if *name == "loading" {
            continue;
        }
        let mut bench = open(&offscreen, world(Lang::Nl));
        let needs = bench.settle();
        assert!(!needs.animating, "{name}");
        assert!(needs.wake_at.is_some(), "{name}");
        bench.click(rail::TOGGLE);
        assert!(bench.draw().animating, "{name}");
        // The name of the button shows after a moment as well.
        bench.settle();
        assert!(!bench.settle().animating, "{name}, month");
    }
}

#[test]
fn the_page_opens_on_today_and_the_wheel_goes_a_day_at_a_time() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    assert_eq!(chosen(&bench), today());
    assert!(!bench.has(rail::TODAY));
    wheel(&mut bench, sheet::DAYS, 2);
    assert_eq!(chosen(&bench), today().add_days(2));
    wheel(&mut bench, sheet::DAYS, -3);
    assert_eq!(chosen(&bench), today().add_days(-1));
    bench.click(rail::TODAY);
    bench.settle();
    assert_eq!(chosen(&bench), today());
}

#[test]
fn a_day_that_is_clicked_comes_to_the_middle_of_the_strip() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let day = today().add_days(4);
    let middle = bench.element(sheet::day_id(today())).rect.center();
    bench.click(sheet::day_id(day));
    bench.settle();
    assert_eq!(chosen(&bench), day);
    let now = bench.element(sheet::day_id(day)).rect.center();
    assert!((now.x - middle.x).abs() < 1.0);
}

#[test]
fn a_strip_that_is_thrown_runs_on_and_stops_on_a_day() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let from = bench.element(sheet::day_id(today())).rect.center();
    bench.act(Input::Down {
        at: from,
        shift: false,
        ctrl: false,
    });
    for step in 1..=10 {
        bench.world.wait(0.01);
        let at = Point::new(from.x - 12.0 * step as f32, from.y);
        bench.act(Input::Move(at));
        bench.draw();
    }
    bench.act(Input::Up(Point::new(from.x - 120.0, from.y)));
    // It is still under way, and goes further than it was pulled.
    assert!(bench.draw().animating);
    bench.settle();
    assert!(!bench.settle().animating);
    let gone = chosen(&bench).days_since(today());
    assert!(gone > 3, "{gone}");
    // The panel is still on this page, and the day stands in the middle.
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    let now = bench.element(sheet::day_id(chosen(&bench))).rect;
    assert!((now.center().x - from.x).abs() < 1.0);
    assert!((now.width() - COLUMN).abs() < 1.0);
}

#[test]
fn the_strip_never_ends_and_asks_for_the_days_it_comes_to() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let mut looked = Vec::new();
    for _ in 0..40 {
        looked.extend(asked(&wheel(&mut bench, sheet::DAYS, 10)));
    }
    let day = today().add_days(400);
    assert_eq!(chosen(&bench), day);
    assert!(looked.contains(&CalendarEffect::Look(day)));
    // Those days are not there yet, and the page says so.
    assert!(!bench.has(agenda::event_id(0)));
}

#[test]
fn the_month_can_turn_around_halfway_without_a_jump() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let day = sheet::day_id(today().week_start());
    let mut last = bench.element(day).rect;
    let start = last;
    bench.click(rail::TOGGLE);
    let mut follow = |bench: &mut Bench<'_>, frames: u32| {
        for _ in 0..frames {
            bench.world.wait(1.0 / 60.0);
            bench.draw();
            let now = bench.element(day).rect;
            let step = (now.center().x - last.center().x).abs();
            assert!(step < 0.8 * COLUMN, "{step}");
            last = now;
        }
        last
    };
    let halfway = follow(&mut bench, 9);
    assert!(halfway.width() < start.width());
    assert!(!bench.has(entry::FIELD) || bench.draw().animating);
    bench.click(rail::TOGGLE);
    follow(&mut bench, 2);
    bench.settle();
    assert_eq!(bench.element(day).rect, start);
    assert!(bench.has(entry::FIELD));
}

#[test]
fn in_the_month_the_wheel_and_the_buttons_turn_a_month_and_escape_folds_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    bench.click(rail::TOGGLE);
    bench.settle();
    wheel(&mut bench, sheet::DAYS, 1);
    assert_eq!(chosen(&bench), today().add_months(1));
    bench.click(rail::EARLIER);
    bench.settle();
    assert_eq!(chosen(&bench), today());
    // The first Escape folds the month, the next one closes the panel.
    assert!(bench.key(Key::Escape).is_empty());
    bench.settle();
    assert!(!bench.has(rail::EARLIER));
    assert_eq!(bench.key(Key::Escape), [Effect::Close]);
}

#[test]
fn the_arrows_walk_along_the_days_and_enter_opens_an_event() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let mut tries = 0;
    while bench.focused() != Some(sheet::day_id(today())) {
        bench.key(Key::Tab);
        tries += 1;
        assert!(tries < 20, "the days are out of reach of Tab");
    }
    bench.key(Key::Right);
    bench.settle();
    assert_eq!(chosen(&bench), today().add_days(1));
    assert_eq!(bench.focused(), Some(sheet::day_id(today().add_days(1))));
    bench.key(Key::Left);
    bench.settle();
    while bench.focused() != Some(agenda::event_id(0)) {
        bench.key(Key::Tab);
        tries += 1;
        assert!(tries < 40, "the agenda is out of reach of Tab");
    }
    bench.key(Key::Enter);
    bench.settle();
    assert!(bench.has(detail::DETAIL));
    bench.key(Key::Escape);
    bench.settle();
    assert!(!bench.has(detail::DETAIL));
}

#[test]
fn a_line_is_shown_as_the_event_it_will_be_before_it_is_saved() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    bench.click(entry::FIELD);
    bench.enter("morgen");
    // A day alone says nothing yet: there is nothing to save.
    assert!(!bench.element(entry::ADD).is_usable());
    assert!(asked(&bench.key(Key::Enter)).is_empty());
    let effects = bench.enter(" 14u30 tandarts");
    assert!(effects.is_empty());
    let words = |bench: &Bench<'_>, index: u64| {
        let id = entry::PREVIEW.child("words").item(index);
        bench.name(id).to_owned()
    };
    assert_eq!(words(&bench, 0), "tandarts");
    assert!(words(&bench, 1).contains("14:30"), "{}", words(&bench, 1));
    let effects = asked(&bench.key(Key::Enter));
    let [CalendarEffect::Add(draft)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(draft.summary, "tandarts");
    bench.settle();
    // The page goes to the day of the event, and the line is empty.
    assert_eq!(chosen(&bench), today().add_days(1));
    assert!(!bench.has(entry::PREVIEW));
}

#[test]
fn escape_takes_away_what_was_typed_before_it_closes_the_panel() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::En));
    bench.click(entry::FIELD);
    bench.enter("tomorrow 9am swim");
    assert!(bench.key(Key::Escape).is_empty());
    assert!(!bench.has(entry::PREVIEW));
    assert_eq!(bench.key(Key::Escape), [Effect::Close]);
}

#[test]
fn at_midnight_today_moves_along() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl).at(minutes(13 * 60 + 3));
    let mut bench = open(&offscreen, world);
    assert_eq!(chosen(&bench), today());
    bench.world.wait(120.0);
    bench.settle();
    assert_eq!(chosen(&bench), today().add_days(1));
    assert!(!bench.has(rail::TODAY));
}

#[test]
fn the_page_wants_the_agenda_and_keeps_what_was_typed_to_itself() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    assert!(bench.wants().has(Want::Agenda));
    let mut page = Calendar::default();
    page.typed.editor.set_text("geheim overleg");
    let cx = |page: &mut Calendar, bench: &mut Bench<'_>| {
        bench.world.lend(1.0, |cx| {
            let agenda = cx.models.planner.unwrap().agenda;
            let entry = agenda.entries().first().unwrap();
            page.detail = Some(Detail::new(agenda::Which::of(entry)));
            entry.event.uid.clone()
        })
    };
    let uid = cx(&mut page, &mut bench);
    let shown = format!("{page:?}");
    assert!(!shown.contains("geheim"));
    assert!(!shown.contains(&uid));
}
