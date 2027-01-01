//! The page on its own: every state of both views passes the review, and
//! every control asks for the right thing and only while it still can.

use super::super::scenes::World;
use super::super::scenes::bench::Bench;
use super::super::scenes::review::{review, review_after};
use super::launcher::{SEARCH, row_id};
use super::levels::{MUTE, SCREEN, VOLUME};
use super::nudge;
use super::quick::button_id;
use super::{Apps, FocusEffect, VIEWS, session, timer};
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::pages::{Effect, PageId, Want};
use crate::strings::Lang;
use crate::system::brightness::Percent;
use crate::system::quick::Action as Wish;
use crate::ui::{Id, Key};

fn idle(lang: Lang) -> World {
    World::quiet(lang).at(0)
}

fn running(lang: Lang) -> World {
    idle(lang).with_focus(State::Full).with_timer(false)
}

fn paused(lang: Lang) -> World {
    idle(lang).with_focus(State::Waiting).with_timer(true)
}

fn nudged(lang: Lang) -> World {
    running(lang).with_nudge()
}

fn over(lang: Lang) -> World {
    idle(lang).with_summary()
}

fn full(lang: Lang) -> World {
    idle(lang).with_system(State::Full)
}

fn empty(lang: Lang) -> World {
    let mut world = idle(lang).with_system(State::Empty);
    world.sound = None;
    world
}

fn loading(lang: Lang) -> World {
    let mut world = full(lang);
    if let Some(board) = world.system.as_mut() {
        board.apps = Apps::Loading;
    }
    world
}

fn failed(lang: Lang) -> World {
    let mut world = idle(lang).with_system(State::Failing);
    if let Some(board) = world.system.as_mut() {
        board.launch_note = Some("Deze app is niet meer te vinden.".to_owned());
    }
    world
}

fn busy(lang: Lang) -> World {
    idle(lang).with_system(State::Busy)
}

fn to_system(bench: &mut Bench<'_>) {
    bench.click(VIEWS.item(1));
}

#[test]
fn nothing_overlaps_or_sticks_out_while_focusing() {
    review(
        PageId::Focus,
        &[
            ("idle", idle),
            ("running", running),
            ("paused", paused),
            ("nudged", nudged),
            ("over", over),
        ],
    );
}

#[test]
fn nothing_overlaps_or_sticks_out_in_the_system_view() {
    review_after(
        PageId::Focus,
        &[
            ("full", full),
            ("empty", empty),
            ("loading", loading),
            ("failed", failed),
            ("busy", busy),
        ],
        &[VIEWS.item(1)],
    );
}

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Focus)
}

fn system(offscreen: &Offscreen, world: World) -> Bench<'_> {
    let mut bench = open(offscreen, world);
    to_system(&mut bench);
    bench.settle();
    bench
}

fn asks(effects: Vec<Effect>) -> Vec<FocusEffect> {
    effects
        .into_iter()
        .map(|effect| match effect {
            Effect::Focus(wish) => wish,
            other => panic!("not an effect of the page: {other:?}"),
        })
        .collect()
}

#[test]
fn a_session_starts_with_the_chosen_length() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, idle(Lang::Nl));
    assert!(bench.click(session::LENGTHS.item(1)).is_empty());
    let started = asks(bench.click(session::START));
    assert_eq!(started, [FocusEffect::Start(50 * 60_000)]);
}

#[test]
fn a_running_session_pauses_extends_and_stops() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, running(Lang::Nl));
    let cases: [(Id, FocusEffect); 3] = [
        (session::PAUSE, FocusEffect::Pause),
        (session::EXTEND, FocusEffect::Extend),
        (session::STOP, FocusEffect::Stop),
    ];
    for (id, wish) in cases {
        assert_eq!(asks(bench.click(id)), [wish]);
    }
}

#[test]
fn a_paused_session_goes_on() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, paused(Lang::Nl));
    assert_eq!(asks(bench.click(session::PAUSE)), [FocusEffect::Resume]);
    assert_eq!(asks(bench.click(timer::PAUSE)), [FocusEffect::ResumeTimer]);
}

#[test]
fn the_timer_starts_pauses_and_stops() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, idle(Lang::Nl));
    let started = asks(bench.click(timer::CHOICE.item(2)));
    assert_eq!(started, [FocusEffect::StartTimer(15 * 60_000)]);

    let mut bench = open(&offscreen, running(Lang::Nl));
    assert_eq!(asks(bench.click(timer::PAUSE)), [FocusEffect::PauseTimer]);
    assert_eq!(asks(bench.click(timer::STOP)), [FocusEffect::StopTimer]);
}

#[test]
fn a_summary_is_put_away() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, over(Lang::Nl));
    assert_eq!(asks(bench.click(session::DISMISS)), [FocusEffect::Dismiss]);
}

#[test]
fn what_is_gone_since_the_frame_asks_for_nothing() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, running(Lang::Nl));
    bench.world.focus = None;
    bench.world.timer = None;
    assert!(bench.click(session::EXTEND).is_empty());

    let mut bench = system(&offscreen, full(Lang::Nl));
    let button = button_id(Wish::SmallScreen);
    if let Some(board) = bench.world.system.as_mut() {
        board.quick.clear();
    }
    assert!(bench.click(button).is_empty());
}

#[test]
fn time_counts_down_on_screen_and_a_page_at_rest_asks_for_no_frames() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, running(Lang::Nl));
    // The bench lets three seconds pass while the page comes to rest.
    assert_eq!(bench.name(session::TIME), "31:57");
    // Once the ring has moved to where it is, only the next second asks.
    bench.world.wait(0.5);
    let needs = bench.draw();
    assert!(!needs.animating);
    assert!(needs.wake_at.is_some());
    bench.world.wait(1.0);
    bench.draw();
    assert_eq!(bench.name(session::TIME), "31:56");

    let needs = open(&offscreen, idle(Lang::Nl)).draw();
    assert!(needs.is_idle());
}

#[test]
fn held_notifications_are_only_counted() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, running(Lang::Nl));
    assert_eq!(bench.name(session::HELD), "3");
}

#[test]
fn only_the_system_view_wants_its_sources() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, full(Lang::Nl));
    assert!(!bench.wants().has(Want::System));
    to_system(&mut bench);
    assert!(bench.wants().has(Want::System));
    bench.click(VIEWS.item(0));
    assert!(!bench.wants().has(Want::System));
}

#[test]
fn the_levels_ask_for_what_they_were_moved_to() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = system(&offscreen, full(Lang::Nl));
    assert_eq!(bench.click(MUTE), [Effect::SetMuted(true)]);

    // With the keyboard on a slider the arrows move it.
    let volume = bench.element(VOLUME).rect;
    let effects = bench.click_at(volume.center());
    assert!(matches!(effects.as_slice(), [.., Effect::SetVolume(_)]));
    let effects = bench.key(Key::Right);
    assert!(matches!(effects.as_slice(), [Effect::SetVolume(_)]));

    let screen = bench.element(SCREEN.item(0)).rect;
    bench.click_at(screen.center());
    let moved = asks(bench.key(Key::End));
    let brightest = FocusEffect::SetBrightness {
        screen: 0,
        percent: Percent::MAX,
    };
    assert_eq!(moved, [brightest]);
}

#[test]
fn a_screen_without_a_slider_is_simply_not_there() {
    let offscreen = Offscreen::new().unwrap();
    let bench = system(&offscreen, failed(Lang::Nl));
    assert!(!bench.has(SCREEN.item(0)));
    assert!(!bench.has(SCREEN.item(1)));
    let bench = system(&offscreen, empty(Lang::Nl));
    assert!(!bench.has(VOLUME));
    assert!(!bench.has(super::levels::BATTERY));
}

#[test]
fn typing_searches_and_enter_opens_the_first() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = system(&offscreen, full(Lang::Nl));
    bench.click(SEARCH);
    bench.enter("kl");
    let first = row_id("Sample.Kladblok");
    let second = row_id("Sample.Klok");
    assert!(bench.has(first) && bench.has(second));
    assert!(bench.element(first).selected);

    let opened = |name: &str| FocusEffect::Open(super::AppId(format!("Sample.{name}")));
    assert_eq!(asks(bench.key(Key::Enter)), [opened("Kladblok")]);
    bench.key(Key::Down);
    assert_eq!(asks(bench.key(Key::Enter)), [opened("Klok")]);
    assert_eq!(asks(bench.click(first)), [opened("Kladblok")]);

    // Escape empties the search before it closes anything.
    bench.click(SEARCH);
    let nothing = super::Typed(String::new());
    assert_eq!(asks(bench.key(Key::Escape)), [FocusEffect::Search(nothing)]);
    assert!(!bench.has(second) || bench.has(row_id("Sample.Agenda")));
    assert_eq!(bench.key(Key::Escape), [Effect::Close]);
}

#[test]
fn a_quick_action_that_cannot_be_done_yet_asks_for_nothing() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = system(&offscreen, full(Lang::Nl));
    let small = button_id(Wish::SmallScreen);
    assert_eq!(
        asks(bench.click(small)),
        [FocusEffect::Quick(Wish::SmallScreen)]
    );

    let mut bench = system(&offscreen, failed(Lang::Nl));
    let keep = button_id(Wish::KeepSelection);
    assert!(bench.has(keep));
    assert!(bench.click(keep).is_empty());
}

#[test]
fn a_nudge_takes_the_place_of_the_count_and_offers_the_way_back() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, nudged(Lang::Nl));
    assert!(!bench.has(session::HELD));
    assert_eq!(bench.name(nudge::APP), "Discord");

    let ignored = Effect::Focus(FocusEffect::IgnoreNudge);
    let back = bench.click(nudge::BACK);
    assert!(matches!(back.as_slice(), [Effect::ShowApp(_), last] if *last == ignored));
    assert_eq!(asks(bench.click(nudge::IGNORE)), [FocusEffect::IgnoreNudge]);

    // With nowhere to go back to there is only the one way.
    if let Some(board) = bench.world.focus_board.as_mut() {
        board.back = None;
    }
    bench.draw();
    assert!(!bench.has(nudge::BACK));
}

#[test]
fn every_change_of_the_search_is_told() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = system(&offscreen, full(Lang::Nl));
    bench.click(SEARCH);
    let typed = asks(bench.enter("kl"));
    let words = super::Typed("kl".to_owned());
    assert_eq!(typed.last(), Some(&FocusEffect::Search(words)));
}

#[test]
fn the_tile_of_the_app_in_front_goes_to_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = idle(Lang::Nl);
    world.system = World::new(Lang::Nl).with_system(State::Full).system;
    let front = world.system.as_ref().and_then(|board| board.front.clone());
    let front = front.expect("an app in front");
    world.windows.push(crate::calls::OpenWindow {
        id: crate::calls::WindowId(9),
        process: front.app.clone(),
        title: front.name.clone(),
        class: String::new(),
    });
    let mut bench = system(&offscreen, world);
    let mark = super::quick::front_id();
    assert_eq!(bench.name(mark), format!("Naar {}", front.name));
    assert!(matches!(bench.click(mark).as_slice(), [Effect::GoToApp(_)]));
}
