//! The media page as a whole, off screen: what each of its states shows,
//! and what its controls ask for.

use super::live::{CLOSER, FURTHER, WATCH};
use super::sound::{MUTE, OUTPUT, VOLUME, player};
use super::timeline::TIMELINE;
use super::transport::{FORWARD, NEXT, PLAY, PREVIOUS, REPEAT, REWIND, SHUFFLE, SPEED, STOP};
use super::wave::WAVE;
use super::*;
use crate::dev::offscreen::Offscreen;
use crate::media::{Command, Control, Controls, Repeat, SessionId, Status as Playback};
use crate::pages::Input;
use crate::pages::input::Wheel;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::media as scene;
use crate::pages::scenes::review::{self, review};
use crate::pages::scenes::world::{LiveSample, World};
use crate::strings::Lang;
use crate::theme::media::WHEEL_NOTCH;
use crate::ui::Key;

const STATES: &[review::State] = &[
    ("usual", scene::music),
    ("every control", scene::everything),
    ("a video", scene::video),
    ("live", scene::live),
    ("trouble", scene::trouble),
    ("blind", scene::blind),
    ("little", scene::little),
    ("nothing", World::quiet),
    ("long", scene::wordy),
    ("long and live", |lang| {
        let mut world = scene::wordy(lang).with_playback(Playback::Playing, all());
        world.live = scene::live(lang).live;
        world.trouble = scene::trouble(lang).trouble;
        world
    }),
];

fn all() -> Controls {
    Control::ALL.into_iter().collect()
}

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Media)
}

fn command(effects: &[Effect]) -> Option<Command> {
    match effects {
        [Effect::Media { command, .. }] => Some(*command),
        _ => None,
    }
}

fn own(effects: &[Effect]) -> Vec<MediaEffect> {
    let own = effects.iter().filter_map(|effect| match effect {
        Effect::MediaPage(effect) => Some(*effect),
        _ => None,
    });
    own.collect()
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Media, STATES);
}

#[test]
fn a_page_at_rest_does_not_ask_for_frames() {
    let offscreen = Offscreen::new().unwrap();
    for (name, world) in STATES {
        // A picture on its way shimmers.
        if *name == "little" {
            continue;
        }
        let mut bench = open(&offscreen, world(Lang::Nl));
        // The timeline takes its step at every whole second and is still
        // before the next one.
        let rests = (0..10).any(|_| {
            bench.world.wait(0.1);
            !bench.draw().animating
        });
        assert!(rests, "{name}");
    }
    // The time turns while it plays, and only then.
    let wake = |world: World| open(&offscreen, world).settle().wake_at;
    assert!(wake(World::new(Lang::Nl)).is_some());
    assert!(wake(World::new(Lang::Nl).paused()).is_none());
}

#[test]
fn every_control_sends_its_command() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::everything(Lang::Nl));
    for (id, wanted) in [
        (STOP, Command::Stop),
        (SHUFFLE, Command::Shuffle(false)),
        (PREVIOUS, Command::Previous),
        (REWIND, Command::Rewind),
        (PLAY, Command::Pause),
        (FORWARD, Command::FastForward),
        (NEXT, Command::Next),
        (REPEAT, Command::Repeat(Repeat::List)),
        (SPEED, Command::Rate(1.25)),
    ] {
        assert_eq!(command(&bench.click(id)), Some(wanted));
    }
}

#[test]
fn a_control_the_session_does_not_have_is_not_there() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, scene::little(Lang::Nl));
    for id in [
        STOP, SHUFFLE, PREVIOUS, REWIND, FORWARD, NEXT, REPEAT, SPEED,
    ] {
        assert!(!bench.has(id));
    }
    assert!(bench.has(PLAY));
    // It cannot seek: the timeline shows and takes nothing.
    assert!(!bench.element(TIMELINE).role.is_interactive());
}

#[test]
fn a_command_the_session_stopped_taking_is_not_sent() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let at = bench.element(NEXT).rect.center();
    bench.world = scene::little(Lang::Nl);
    assert!(bench.click_at(at).is_empty());
}

#[test]
fn the_timeline_scrubs_while_held_and_seeks_when_let_go() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let bar = bench.element(TIMELINE).rect;
    let at = |share: f32| Point::new(bar.left() + share * bar.width(), bar.center().y);
    bench.act(Input::Move(at(0.5)));
    let down = Input::Down {
        at: at(0.5),
        shift: false,
        ctrl: false,
    };
    assert!(matches!(
        own(&bench.act(down))[..],
        [MediaEffect::Scrub { .. }]
    ));
    let moved = own(&bench.act(Input::Move(at(0.75))));
    assert!(matches!(moved[..], [MediaEffect::Scrub { .. }]));
    let [MediaEffect::Seek { session, to_ms }] = own(&bench.act(Input::Up(at(0.75))))[..] else {
        panic!("letting go did not seek");
    };
    assert_eq!(session, SessionId(1));
    // Three quarters of 3:48, give or take the width of the knob.
    assert!((165_000..178_000).contains(&to_ms), "{to_ms}");
}

#[test]
fn escape_calls_a_drag_off_and_arrows_jump() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let middle = bench.element(TIMELINE).rect.center();
    bench.act(Input::Move(middle));
    bench.act(Input::Down {
        at: middle,
        shift: false,
        ctrl: false,
    });
    assert_eq!(own(&bench.key(Key::Escape)), [MediaEffect::ScrubCancel]);
    bench.act(Input::Up(middle));

    let now = bench.world.now_ms();
    let position = |bench: &Bench<'_>| {
        let media = &bench.world.media.as_ref().unwrap().media;
        media.position_ms(SessionId(1), now).unwrap()
    };
    let from = position(&bench);
    let [MediaEffect::Seek { to_ms, .. }] = own(&bench.key(Key::Right))[..] else {
        panic!("the arrow did not seek");
    };
    assert!(to_ms.abs_diff(from + 5_000) < 1_500, "{from} {to_ms}");
}

#[test]
fn the_volume_turns_and_a_muted_output_sounds_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::little(Lang::Nl));
    assert_eq!(bench.click(MUTE), [Effect::SetMuted(false)]);
    let bar = bench.element(VOLUME).rect;
    let loud = Point::new(bar.right() - 20.0, bar.center().y);
    let effects = bench.click_at(loud);
    assert_eq!(effects[0], Effect::SetMuted(false));
    assert!(matches!(effects[1], Effect::SetVolume(volume) if volume > 0.7));
    // Softer leaves it muted.
    let soft = Point::new(bar.left() + 20.0, bar.center().y);
    let effects = bench.click_at(soft);
    assert!(
        effects
            .iter()
            .all(|effect| matches!(effect, Effect::SetVolume(_)))
    );
}

#[test]
fn a_player_can_be_picked_and_the_output_is_for_windows() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    assert!(bench.element(player(SessionId(1))).selected);
    let picked = own(&bench.click(player(SessionId(2))));
    assert_eq!(picked, [MediaEffect::Choose(SessionId(2))]);
    assert_eq!(bench.name(OUTPUT), "Boekenplank");
    assert_eq!(own(&bench.click(OUTPUT)), [MediaEffect::ChooseOutput]);
}

#[test]
fn the_player_that_plays_is_in_view() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, scene::wordy(Lang::Nl));
    let row = bench.element(player(SessionId(3)));
    assert!(row.selected);
    assert_eq!(row.visible.height(), row.rect.height());
}

#[test]
fn the_live_picture_zooms_at_the_pointer_and_moves_with_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::video(Lang::Nl));
    assert_eq!(own(&bench.click(WATCH)), [MediaEffect::WatchLive]);
    let mut bench = open(&offscreen, scene::live(Lang::Nl));
    assert_eq!(own(&bench.click(WATCH)), [MediaEffect::StopLive]);
    let before = match bench.world.live {
        LiveSample::Shown(view) => view,
        _ => panic!("the scene shows a window"),
    };
    let look = |effects: &[Effect]| match own(effects)[..] {
        [MediaEffect::LookAt(view)] => view,
        _ => panic!("no other view was asked for"),
    };
    assert!(look(&bench.click(CLOSER)).zoom() > before.zoom());
    assert!(look(&bench.click(FURTHER)).zoom() < before.zoom());
    let at = bench.element(VIDEO).rect.center();
    let wheel = Input::Wheel(Wheel {
        at,
        dx: 0,
        dy: WHEEL_NOTCH,
    });
    assert!(look(&bench.act(wheel)).zoom() > before.zoom());

    bench.act(Input::Move(at));
    assert!(
        bench
            .act(Input::Down {
                at,
                shift: false,
                ctrl: false
            })
            .is_empty()
    );
    let moved = look(&bench.act(Input::Move(Point::new(at.x + 20.0, at.y + 10.0))));
    assert_eq!(moved.zoom(), before.zoom());
    assert_ne!(moved, before);
    bench.act(Input::Up(at));
    // The arrows move it too, and do not turn the page.
    let effects = bench.key(Key::Right);
    assert_ne!(look(&effects), before);
}

#[test]
fn what_the_page_wants_goes_with_what_plays() {
    let offscreen = Offscreen::new().unwrap();
    let wants = |world: World| open(&offscreen, world).wants();
    let playing = wants(World::new(Lang::Nl));
    assert!(playing.has(Want::Spectrum) && playing.has(Want::Artwork));
    let paused = wants(World::new(Lang::Nl).paused());
    assert!(!paused.has(Want::Spectrum) && paused.has(Want::Artwork));
    let quiet = wants(World::quiet(Lang::Nl));
    assert_eq!(quiet, Wants::NONE.with(Want::Players));
}

#[test]
fn trouble_is_said_and_blindness_can_be_tried_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::blind(Lang::Nl));
    assert_eq!(own(&bench.click(RETRY)), [MediaEffect::Retry]);
    let bench = open(&offscreen, scene::trouble(Lang::Nl));
    assert!(!bench.has(WAVE) && !bench.has(VIDEO));
    let bench = open(&offscreen, World::new(Lang::Nl));
    assert!(bench.has(WAVE));
}

#[test]
fn the_icons_of_a_player_go_to_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::music(Lang::En));
    let mark = crate::pages::badge::id(crate::pages::shared::ARTWORK.element());
    assert_eq!(bench.name(mark), "Go to Spotify");
    assert!(matches!(bench.click(mark).as_slice(), [Effect::GoToApp(_)]));
    let session = bench.world.media.as_ref().unwrap().media.sessions()[0].id();
    let tile = crate::pages::badge::id(player(session));
    assert!(matches!(bench.click(tile).as_slice(), [Effect::GoToApp(_)]));
    // The rest of the row still chooses the player.
    assert_eq!(
        own(&bench.click(player(session))),
        [MediaEffect::Choose(session)]
    );
}
