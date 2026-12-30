//! The calls page as a whole, off screen.

use super::about::{APP, DURATION, RETURN, TROUBLE};
use super::devices::{CAMERA_STATE, MIC_STATE, MUTE};
use super::*;
use crate::calls::NotRaised;
use crate::calls::mirror::CameraError;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review::{self, review};
use crate::pages::scenes::world::minutes;
use crate::strings::Lang;

fn in_call(lang: Lang) -> World {
    World::quiet(lang).at(minutes(3)).with_call(State::Full)
}

fn long(lang: Lang) -> World {
    let mut world = World::quiet(lang).at(minutes(3)).with_call(State::Busy);
    world.call_trouble = Some(CallTrouble::Raise(NotRaised::Refused));
    world
}

const STATES: &[review::State] = &[
    ("usual", in_call),
    ("none", World::quiet),
    ("long", long),
    ("no microphone", |lang| {
        let mut world = in_call(lang);
        world.microphone = None;
        world
    }),
    ("muted, nobody calling", |lang| {
        let mut world = World::quiet(lang);
        world.microphone = Some(true);
        world
    }),
    ("minimised", |lang| {
        let mut world = in_call(lang);
        world.picture_trouble = Some(crate::live_view::NotShown::Minimized);
        world
    }),
    ("unread", |lang| {
        let mut world = World::quiet(lang);
        world.call_trouble = Some(CallTrouble::Raise(NotRaised::Gone));
        world
    }),
];

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Calls)
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Calls, STATES);
}

#[test]
fn the_page_says_who_how_long_and_how_the_devices_stand() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, in_call(Lang::Nl));
    assert_eq!(bench.name(APP), "Zoom");
    // The bench settles for three seconds before it is looked at.
    assert_eq!(bench.name(DURATION), "4:03");
    assert_eq!(bench.name(MIC_STATE), "Aan");
    assert_eq!(bench.name(CAMERA_STATE), "Aan");
    assert!(!bench.has(TROUBLE));
    let mut large = open(&offscreen, long(Lang::Nl));
    large.host.set_text_scale(2.25);
    large.draw();
    assert!(large.has(TROUBLE), "the sentence stays with large text");
    let bench = open(&offscreen, long(Lang::En));
    assert_eq!(bench.name(CAMERA_STATE), "Off");
    assert!(bench.has(CALL_VIEW));
}

#[test]
fn the_controls_ask_for_the_right_thing() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, in_call(Lang::Nl));
    assert!(matches!(
        bench.click(RETURN).as_slice(),
        [Effect::ShowApp(_)]
    ));
    let mute = [Effect::Calls(CallsEffect::MuteMicrophone(true))];
    assert_eq!(bench.click(MUTE), mute);
    assert!(bench.click(MIRROR_BUTTON).is_empty());
    assert!(bench.wants().has(Want::Camera));
}

#[test]
fn a_control_of_something_that_is_gone_asks_for_nothing() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, in_call(Lang::Nl));
    let back = bench.element(RETURN).rect.center();
    let mute = bench.element(MUTE).rect.center();
    bench.world.call = None;
    bench.world.microphone = None;
    assert!(bench.click_at(back).is_empty());
    assert!(bench.click_at(mute).is_empty());
}

#[test]
fn the_mirror_shows_a_picture_or_why_there_is_none() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::quiet(Lang::Nl).with_mirror());
    assert!(!bench.wants().has(Want::Camera));
    assert!(!bench.has(MIRROR));
    bench.click(MIRROR_BUTTON);
    assert_eq!(bench.name(MIRROR), "Beeld van je camera");
    assert_eq!(bench.name(MIRROR_BUTTON), "Spiegel sluiten");
    bench.world.camera_trouble = Some(CameraError::NotFound);
    bench.draw();
    let sentence = CameraError::NotFound.sentence(Lang::Nl);
    assert_eq!(bench.name(MIRROR), sentence);
}

#[test]
fn the_page_works_with_the_keyboard_and_escape_closes_the_mirror() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::quiet(Lang::Nl));
    for _ in 0..8 {
        if bench.focused() == Some(MIRROR_BUTTON) {
            break;
        }
        bench.key(Key::Tab);
    }
    bench.key(Key::Enter);
    assert!(bench.wants().has(Want::Camera));
    assert!(bench.key(Key::Escape).is_empty());
    assert!(!bench.wants().has(Want::Camera));
}

#[test]
fn only_the_duration_asks_for_frames() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, in_call(Lang::Nl));
    // Between two seconds, so no digit is rolling.
    bench.world.wait(0.9);
    let needs = bench.draw();
    assert!(!needs.animating && needs.wake_at.is_some());
    let mut bench = open(&offscreen, World::quiet(Lang::Nl));
    assert!(!bench.draw().animating);
}
