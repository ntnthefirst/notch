//! The home page as a whole, off screen: what each of its states shows,
//! and what its controls ask for.

mod widgets;

use super::media::{NEXT, PLAY, PREVIOUS};
use super::next::EVENT;
use super::tile::{ACTION, FIGURE, SECOND, TILE};
use super::week::DAY;
use super::*;
use crate::calendar::sync::Failure;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::media::{Command, Control, Status};
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review::{self, review};
use crate::pages::scenes::world::minutes;
use crate::pages::scenes::{Calendars, THIRDS, World, filled};
use crate::pages::shared::ARTWORK;
use crate::pages::{Effect, SmartEffect};
use crate::smart::context::Offer;
use crate::strings::Lang;

const STATES: &[review::State] = &[
    ("usual", World::new),
    ("quiet", World::quiet),
    ("before a meeting", World::before_meeting),
    ("in a meeting", |lang| {
        World::before_meeting(lang).at(minutes(6))
    }),
    ("long", World::long),
    ("in a call", |lang| {
        World::quiet(lang).at(minutes(3)).with_call(State::Full)
    }),
    ("focus, loading", |lang| {
        let mut world = World::new(lang).with_focus(State::Full);
        world.calendars = Calendars::Loading;
        world.has_artwork = false;
        world
    }),
    ("paused timer, empty week", |lang| {
        let mut world = World::quiet(lang).at(0).with_timer(true);
        world.calendars = Calendars::Ready(None);
        world
    }),
    ("a conversion that failed", |lang| {
        World::new(lang).with_finished_job(0, true)
    }),
    ("for the app in front", |lang| {
        World::new(lang).in_front("Verkenner", &[Offer::Convert], 1_204)
    }),
    ("for a meeting app", |lang| {
        World::quiet(lang).in_front("Webex", MEETING_APP, 0)
    }),
    ("failed calendar", |lang| {
        World::new(lang).with_calendar(State::Failing)
    }),
    ("failed calendar in a full week", |lang| {
        let mut world = World::long(lang);
        world.calendars = Calendars::Ready(Some(Failure::Offline));
        world
    }),
    ("more than fits", |lang| {
        filled(lang).with_focus(State::Full)
    }),
    ("files and a note", |lang| {
        let mut world = filled(lang);
        (world.media, world.calendars) = (None, Calendars::None);
        world
    }),
    ("only a calendar", |lang| {
        let mut world = World::new(lang);
        world.media = None;
        world
    }),
    ("fixed, music", |lang| filled(lang).with_fixed(THIRDS[0])),
    ("fixed, clock", |lang| {
        filled(lang).with_focus(State::Full).with_fixed(THIRDS[1])
    }),
    ("fixed, lists", |lang| filled(lang).with_fixed(THIRDS[2])),
    ("fixed, no music", |lang| {
        World::quiet(lang).with_fixed(THIRDS[0])
    }),
    ("fixed, no focus", |lang| {
        World::quiet(lang).with_fixed(THIRDS[1])
    }),
    ("fixed, no lists", |lang| {
        World::quiet(lang).with_fixed(THIRDS[2])
    }),
];

const MEETING_APP: &[Offer] = &[Offer::MuteMicrophone, Offer::Mirror];

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Home)
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Home, STATES);
}

#[test]
fn a_page_at_rest_does_not_ask_for_frames() {
    let offscreen = Offscreen::new().unwrap();
    for (name, world) in STATES {
        // A spinner is the one thing that moves on a page at rest.
        if name.contains("loading") {
            continue;
        }
        let mut bench = open(&offscreen, world(Lang::Nl));
        // Between two seconds: a figure that counts them has rolled on.
        bench.world.wait(0.9);
        let needs = bench.draw();
        assert!(!needs.animating, "{name}");
        // The clock and the countdowns still turn. Lists have neither.
        assert_eq!(needs.wake_at.is_some(), !name.ends_with("lists"), "{name}");
    }
}

#[test]
fn the_transport_sends_what_the_session_allows() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let mut asked = |id| match bench.click(id).as_slice() {
        [Effect::Media { command, .. }] => Some(*command),
        _ => None,
    };
    assert_eq!(asked(PREVIOUS), Some(Command::Previous));
    assert_eq!(asked(PLAY), Some(Command::Pause));
    assert_eq!(asked(NEXT), Some(Command::Next));
}

#[test]
fn a_control_the_session_does_not_have_is_not_there() {
    let offscreen = Offscreen::new().unwrap();
    let only_play = [Control::Play, Control::Pause].into_iter().collect();
    let world = World::new(Lang::Nl).with_playback(Status::Paused, only_play);
    let mut bench = open(&offscreen, world);
    assert!(!bench.has(PREVIOUS) && !bench.has(NEXT));
    assert_eq!(bench.name(PLAY), "Afspelen");
    assert!(matches!(
        bench.click(PLAY).as_slice(),
        [Effect::Media {
            command: Command::Play,
            ..
        }]
    ));
}

#[test]
fn a_command_the_session_stopped_taking_is_not_sent() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let at = bench.element(NEXT).rect.center();
    let only_play = [Control::Play, Control::Pause].into_iter().collect();
    bench.world = World::new(Lang::Nl).with_playback(Status::Playing, only_play);
    // The button is still on screen: no frame came in between.
    assert!(bench.click_at(at).is_empty());
}

#[test]
fn the_tile_joins_the_meeting_and_goes_back_to_the_call() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::before_meeting(Lang::Nl));
    assert_eq!(bench.name(FIGURE), "4 min");
    assert!(matches!(
        bench.click(ACTION).as_slice(),
        [Effect::OpenLink(link)] if link.as_str().starts_with("https://")
    ));
    let world = World::quiet(Lang::Nl).at(minutes(3)).with_call(State::Full);
    let mut bench = open(&offscreen, world);
    assert!(matches!(
        bench.click(ACTION).as_slice(),
        [Effect::ShowApp(_)]
    ));
}

#[test]
fn the_meeting_on_the_tile_is_not_told_twice() {
    let offscreen = Offscreen::new().unwrap();
    let titles = |world: World| {
        let bench = open(&offscreen, world);
        let title = |index| EVENT.item(index).child("title");
        [0, 1].map(|index| bench.name(title(index)).to_owned())
    };
    let early = titles(World::new(Lang::Nl));
    let soon = titles(World::before_meeting(Lang::Nl));
    assert_eq!(early[0], soon[0]);
    assert_ne!(early[1], soon[1]);
}

#[test]
fn the_tile_says_what_it_is_about() {
    let offscreen = Offscreen::new().unwrap();
    let label = |world: World| {
        let world = world.with_fixed(THIRDS[0]);
        open(&offscreen, world).name(TILE).to_owned()
    };
    assert_eq!(label(World::new(Lang::Nl)), "Vandaag");
    assert_eq!(label(World::new(Lang::En)), "Today");
    let focus = World::new(Lang::Nl).with_focus(State::Full);
    assert_eq!(label(focus), "Focus");
}

#[test]
fn the_strip_moves_on_at_midnight() {
    let offscreen = Offscreen::new().unwrap();
    // The samples are at 10:56; nothing on this page turns by itself.
    let evening = minutes(13 * 60 + 4) - 30_000;
    let mut world = World::quiet(Lang::Nl).with_timer(true).at(evening);
    world.calendars = Calendars::Ready(None);
    let mut bench = open(&offscreen, world);
    let (tuesday, wednesday) = (DAY.item(1), DAY.item(2));
    assert!(bench.element(tuesday).selected);
    let now = bench.world.now_ms() as f64 / 1_000.0;
    let wake = bench.draw().wake_at.unwrap() - now;
    assert!(wake <= 30.0, "{wake}");
    bench.world.wait(wake);
    bench.draw();
    assert!(bench.element(wednesday).selected && !bench.element(tuesday).selected);
}

#[test]
fn the_page_asks_for_artwork_only_while_something_plays() {
    let offscreen = Offscreen::new().unwrap();
    let wants = |world: World| open(&offscreen, world).wants();
    let playing = wants(World::new(Lang::Nl));
    assert!(playing.has(Want::Artwork) && playing.has(Want::Agenda));
    assert!(!playing.has(Want::Waveform) && !playing.has(Want::Keyboard));
    let quiet = wants(World::quiet(Lang::Nl));
    assert!(!quiet.has(Want::Artwork) && quiet.has(Want::Agenda));
}

#[test]
fn the_picture_carries_the_app_it_comes_from() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, World::new(Lang::Nl));
    let app = bench.name(ARTWORK.element().child("app"));
    assert!(app.ends_with("Spotify"), "{app}");
}

#[test]
fn the_tile_shows_a_finished_conversion_and_leads_to_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(
        &offscreen,
        World::quiet(Lang::Nl).with_finished_job(1_000, false),
    );
    assert_eq!(bench.name(FIGURE), "Klaar");
    match bench.click(ACTION).as_slice() {
        [] => assert_eq!(bench.host.current(), Some(PageId::Tray)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_tile_offers_what_fits_the_app_in_front() {
    let offscreen = Offscreen::new().unwrap();
    let asks = |offer| [Effect::Smart(SmartEffect::Offer(offer))];
    let world = World::quiet(Lang::Nl).in_front("Zoom", MEETING_APP, 0);
    let mut bench = open(&offscreen, world);
    assert_eq!(bench.name(TILE), "Voor deze app");
    assert_eq!(bench.name(FIGURE), "Zoom");
    assert_eq!(bench.click(ACTION), asks(Offer::MuteMicrophone));
    assert_eq!(bench.click(SECOND), asks(Offer::Mirror));
    // What is going on goes first.
    let world = World::quiet(Lang::Nl)
        .with_fixed(THIRDS[0])
        .with_focus(State::Full);
    let busy = open(&offscreen, world.in_front("Zoom", MEETING_APP, 0));
    assert_eq!(busy.name(TILE), "Focus");
    assert!(!busy.has(SECOND));
}

#[test]
fn the_mark_of_the_player_goes_to_it_and_the_rest_stays() {
    let offscreen = Offscreen::new().unwrap();
    let mark = crate::pages::badge::id(ARTWORK.element());
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    assert_eq!(bench.name(mark), "Naar Spotify");
    match bench.click(mark).as_slice() {
        [Effect::GoToApp(target)] => {
            assert_eq!(target.app_id, "Spotify.exe");
            assert_eq!(target.title, "Avondrood");
        }
        other => panic!("{other:?}"),
    }
    // Without a window there is no way to a bare program, and no button.
    let mut world = World::new(Lang::Nl);
    world.windows.clear();
    let mut bench = open(&offscreen, world);
    assert_eq!(bench.name(mark), "Speelt in Spotify");
    assert!(bench.click(mark).is_empty());
}
