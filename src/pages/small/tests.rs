//! The small notch off screen: what it shows for each combination of
//! things going on, and what its gestures ask the app for.

use super::draw::{DATE, FIGURE, LEVEL, RING_ID, TIME, WAVE, WORDS};
use super::reminder::SNOOZE;
use super::*;
use crate::accessibility::audit;
use crate::ai::Tool;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::pages::PageId;
use crate::pages::calendar::CalendarEffect;
use crate::pages::scenes::bench::{Bench, NOTCH as BODY};
use crate::pages::scenes::review::TEXTS;
use crate::pages::scenes::world::minutes;
use crate::pages::scenes::{Calendars, World};
use crate::pages::shared::ARTWORK;
use crate::smart::context::Offer;
use crate::strings::Lang;
use crate::theme::media::{SWIPE_DISTANCE, WHEEL_NOTCH};
use crate::ui::{Key, Stroke};

const MEETING_APP: &[Offer] = &[Offer::MuteMicrophone, Offer::Mirror];

/// A small notch, drawn once.
fn small(offscreen: &Offscreen, world: World) -> Bench<'_> {
    let mut bench = Bench::new(offscreen, world);
    bench.draw_small();
    bench
}

/// What the notch shows of the things that can be going on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Clock,
    Music,
    Call,
    Countdown,
    Meeting,
}

fn shows(bench: &Bench<'_>) -> Shows {
    let words = || {
        let frame = bench.host.kit().frame();
        frame.get(WORDS).map(|words| frame.name(words))
    };
    if bench.has(WAVE) {
        assert!(bench.has(ARTWORK.element()));
        Shows::Music
    } else if bench.has(RING_ID) {
        Shows::Countdown
    } else if bench.has(TIME) {
        assert!(bench.has(DATE));
        Shows::Clock
    } else if words() == Some("Zoom") {
        Shows::Call
    } else {
        Shows::Meeting
    }
}

/// The world with each of the things going on or not, `since_ms` after
/// the moment of the samples, which is four minutes before the meeting.
fn world_with([music, call, focus, meeting]: [bool; 4], since_ms: i64) -> World {
    let mut world = World::quiet(Lang::Nl).at(since_ms);
    if music {
        world = world.with_media(State::Full);
    }
    if call {
        world = world.with_call(State::Full);
    }
    if focus {
        world = world.with_focus(State::Full);
    }
    if meeting {
        world = world.with_calendar(State::Full);
    }
    world
}

#[test]
fn the_most_important_thing_shows_for_every_combination() {
    let offscreen = Offscreen::new().unwrap();
    for bits in 0..16_u8 {
        let is = |bit: u8| bits & (1 << bit) != 0;
        let going_on = [is(0), is(1), is(2), is(3)];
        let [music, call, focus, meeting] = going_on;
        // The call the user is in, then the meeting that comes up, then
        // what they set for themselves, then what only plays along.
        let expected = if call {
            Shows::Call
        } else if meeting {
            Shows::Meeting
        } else if focus {
            Shows::Countdown
        } else if music {
            Shows::Music
        } else {
            Shows::Clock
        };
        let bench = small(&offscreen, world_with(going_on, 0));
        assert_eq!(shows(&bench), expected, "{going_on:?}");
        // With the meeting about to start, that comes before everything.
        let bench = small(&offscreen, world_with(going_on, minutes(3)));
        let expected = if meeting { Shows::Meeting } else { expected };
        assert_eq!(shows(&bench), expected, "{going_on:?}, starting");
    }
}

#[test]
fn a_timer_shows_like_a_focus_session_and_after_it() {
    let offscreen = Offscreen::new().unwrap();
    let timer = small(&offscreen, World::quiet(Lang::Nl).at(0).with_timer(false));
    assert_eq!(timer.name(FIGURE), "3 min");
    let both = World::quiet(Lang::Nl).at(0).with_timer(false);
    let both = small(&offscreen, both.with_focus(State::Full));
    assert_eq!(both.name(FIGURE), "32 min");
    // The last minutes count in seconds, and something paused says so.
    let last = World::quiet(Lang::Nl).at(minutes(2)).with_timer(false);
    assert_eq!(small(&offscreen, last).name(FIGURE), "1:00");
    let paused = small(&offscreen, World::quiet(Lang::Nl).at(0).with_timer(true));
    assert_eq!(paused.name(WORDS), "Gepauzeerd");
}

#[test]
fn a_calendar_that_loads_or_is_not_there_leaves_the_clock() {
    let offscreen = Offscreen::new().unwrap();
    for calendars in [Calendars::None, Calendars::Loading, Calendars::Ready(None)] {
        let mut world = World::quiet(Lang::En);
        world.calendars = calendars;
        assert_eq!(shows(&small(&offscreen, world)), Shows::Clock);
    }
}

#[test]
fn everything_stays_on_the_notch_at_every_text_size() {
    let offscreen = Offscreen::new().unwrap();
    for text in TEXTS {
        for lang in Lang::ALL {
            let quiet = World::quiet(lang);
            let worlds = [
                World::new(lang),
                World::long(lang),
                World::before_meeting(lang).at(minutes(6)),
                World::quiet(lang).at(minutes(3)).with_call(State::Full),
                World::quiet(lang).at(0).with_timer(true),
                World::new(lang).with_reminder("Tandarts en daarna boodschappen", Some(10)),
                World::new(lang).with_reminder("Tandarts", None),
                World::new(lang).asked_by(Some(Tool::ClaudeCode)),
                World::new(lang).asked_by(None),
                World::new(lang).with_download("jaarverslag 2026.docx", true),
                World::new(lang).with_nudge().with_nudge_on_the_notch(),
                World::new(lang)
                    .in_front("Microsoft Edge", MEETING_APP, 0)
                    .offered_on_the_notch(),
                quiet,
            ];
            for world in worlds {
                let mut bench = Bench::new(&offscreen, world);
                bench.host.set_text_scale(text);
                bench.draw_small();
                on_the_notch(&bench);
                // The same with the volume in its place.
                bench.act(wheel(0, WHEEL_NOTCH));
                bench.draw_small();
                assert!(bench.has(LEVEL));
                on_the_notch(&bench);
            }
        }
    }
}

/// Every element lies on the notch and beside every other.
fn on_the_notch(bench: &Bench<'_>) {
    let frame = bench.host.kit().frame();
    assert_eq!(audit(frame), []);
    let inner: Vec<_> = frame
        .elements()
        .iter()
        .filter(|element| element.id != NOTCH)
        .collect();
    assert!(!inner.is_empty());
    for (index, element) in inner.iter().enumerate() {
        let name = frame.name(element);
        assert_eq!(element.rect.union(&BODY), BODY, "{name}");
        assert!(!name.is_empty(), "{:?}", element.role);
        for other in &inner[index + 1..] {
            let shared = element.rect.intersection(&other.rect);
            assert!(shared.is_empty(), "{name} and {}", frame.name(other));
        }
    }
}

fn wheel(dx: i32, dy: i32) -> Input {
    let at = BODY.center();
    Input::Wheel(Wheel { at, dx, dy })
}

fn commands(effects: &[Effect]) -> Vec<Command> {
    let command = |effect: &Effect| match effect {
        Effect::Media { command, .. } => *command,
        other => panic!("{other:?}"),
    };
    effects.iter().map(command).collect()
}

#[test]
fn a_click_or_a_key_opens_the_panel_and_a_swipe_does_not() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = small(&offscreen, World::new(Lang::Nl));
    let start = BODY.center();
    let down = Input::Down {
        at: start,
        shift: false,
        ctrl: false,
    };
    assert!(bench.act(down.clone()).is_empty());
    assert_eq!(bench.act(Input::Up(start)), [Effect::Open]);
    bench.act(down);
    let end = Point::new(start.x - SWIPE_DISTANCE - 1.0, start.y);
    assert_eq!(commands(&bench.act(Input::Move(end))), [Command::Next]);
    // Once per swipe, and letting go is no click.
    assert!(bench.act(Input::Move(start)).is_empty());
    assert!(bench.act(Input::Up(start)).is_empty());
    bench.act(Input::Key(Stroke::new(Key::Tab)));
    assert_eq!(
        bench.act(Input::Key(Stroke::new(Key::Enter))),
        [Effect::Open]
    );
}

#[test]
fn two_fingers_sideways_change_the_track_once() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = small(&offscreen, World::new(Lang::Nl));
    let mut effects = Vec::new();
    for _ in 0..10 {
        bench.world.wait(0.02);
        effects.extend(bench.act(wheel(WHEEL_NOTCH / 2, 0)));
    }
    assert_eq!(commands(&effects).len(), 1);
}

#[test]
fn a_track_the_session_cannot_skip_is_left_alone() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = small(&offscreen, World::quiet(Lang::Nl));
    assert!(bench.act(wheel(3 * WHEEL_NOTCH, 0)).is_empty());
}

#[test]
fn the_wheel_changes_the_volume_and_shows_it_for_a_moment() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = small(&offscreen, World::new(Lang::Nl));
    let volume = |effects: Vec<Effect>| match effects.as_slice() {
        [Effect::SetVolume(volume)] => (volume * 100.0).round(),
        other => panic!("{other:?}"),
    };
    assert_eq!(volume(bench.act(wheel(0, WHEEL_NOTCH))), 44.0);
    // The device has not answered yet: the next notch, at a calm pace,
    // goes on from there.
    bench.world.wait(0.5);
    assert_eq!(volume(bench.act(wheel(0, WHEEL_NOTCH))), 46.0);
    bench.draw_small();
    assert_eq!(bench.name(FIGURE), "46%");
    assert!(bench.has(LEVEL));
    bench.world.wait(ECHO_SECONDS + 0.1);
    bench.draw_small();
    assert!(!bench.has(LEVEL) && bench.has(WAVE));
}

#[test]
fn a_middle_click_mutes_and_turning_the_volume_up_undoes_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = small(&offscreen, World::new(Lang::Nl));
    let click = Input::MiddleClick(BODY.center());
    assert_eq!(bench.act(click.clone()), [Effect::SetMuted(true)]);
    if let Some(sound) = bench.world.sound.as_mut() {
        sound.muted = true;
    }
    assert_eq!(bench.act(click), [Effect::SetMuted(false)]);
    let effects = bench.act(wheel(0, WHEEL_NOTCH));
    assert!(matches!(
        effects.as_slice(),
        [Effect::SetMuted(false), Effect::SetVolume(_)]
    ));
    // Without a device that plays there is nothing to change.
    bench.world.sound = None;
    assert!(bench.act(wheel(0, WHEEL_NOTCH)).is_empty());
}

#[test]
fn a_finished_conversion_shows_until_it_is_old() {
    let offscreen = Offscreen::new().unwrap();
    let world = |age_ms, failed| {
        World::quiet(Lang::Nl)
            .with_media(State::Full)
            .with_finished_job(age_ms, failed)
    };
    let bench = small(&offscreen, world(1_000, false));
    assert_eq!(bench.name(FIGURE), "Klaar");
    assert_eq!(bench.name(WORDS), "3 bestanden");
    let bench = small(&offscreen, world(1_000, true));
    assert_eq!(bench.name(FIGURE), "Mislukt");
    let bench = small(&offscreen, world(5 * 60_000, false));
    assert!(bench.has(WAVE), "by now the music matters more");
}

#[test]
fn a_reminder_takes_the_notch_and_its_buttons_answer_it() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl).with_reminder("Tandarts", Some(10));
    let mut bench = small(&offscreen, world);
    assert_eq!(bench.name(FIGURE), "10 min");
    assert_eq!(bench.name(WORDS), "Tandarts");
    assert!(!bench.has(WAVE));
    let mut press = |id| {
        let at = bench.element(id).rect.center();
        bench.act(Input::Down {
            at,
            shift: false,
            ctrl: false,
        });
        assert_eq!(bench.host.is_held(), id != NOTCH);
        bench.act(Input::Up(at))
    };
    let snoozed = press(SNOOZE);
    let [Effect::Calendar(CalendarEffect::Snooze(id))] = snoozed.as_slice() else {
        panic!("{snoozed:?}");
    };
    let seen = Effect::Calendar(CalendarEffect::Seen(id.clone()));
    assert_eq!(press(SEEN), std::slice::from_ref(&seen));
    // Opening the panel on it is having seen it, on the calendar.
    assert_eq!(press(NOTCH), [seen, Effect::Open]);
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
}

#[test]
fn a_reminder_counts_down_by_the_minute_and_then_says_now() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::quiet(Lang::Nl).with_reminder("Tandarts", Some(2));
    let mut bench = small(&offscreen, world);
    let wake = bench.draw_small().wake_at.unwrap();
    let now = bench.world.now_ms() as f64 / 1_000.0;
    assert!(wake > now && wake - now <= 60.0);
    bench.world.wait(61.0);
    bench.draw_small();
    assert_eq!(bench.name(FIGURE), "1 min");
    bench.world.wait(60.0);
    bench.draw_small();
    assert_eq!(bench.name(FIGURE), "nu");
}
