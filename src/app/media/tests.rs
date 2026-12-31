//! The media part over the fakes of a test profile: what the user does on
//! the page, what is asked of the ports, and what the page is lent next.

mod live;
mod stage;

use stage::*;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::media::listening::{Capture, Deaf};
use crate::media::players::fake::Call;
use crate::media::players::{MediaEvent, Unwatched};
use crate::media::{ArtworkId, Command, Repeat, Status, TimelineReading, Track, Update};
use crate::pages::media::MediaEffect;
use crate::pages::{Effect, Want};
use crate::platform::png::Codec;
use crate::sound::{Change, DeviceEvent, Level as SoundLevel, SoundError};
use crate::strings::Lang;
use crate::theme::media::WAVE_BANDS;
use crate::theme::media_page::WAVE_BANDS as SPECTRUM_BANDS;
use crate::ui::Picture;

#[test]
fn a_command_and_the_volume_reach_their_ports() {
    let mut stage = Stage::new();
    stage.show();
    let effects = [
        Effect::Media {
            session: SONG,
            command: Command::Repeat(Repeat::List),
        },
        Effect::SetVolume(0.7),
        Effect::SetMuted(true),
    ];
    for effect in &effects {
        assert!(stage.part.carry_out(effect, PANEL, stage.now.get()));
    }
    assert!(!stage.part.carry_out(&Effect::Close, PANEL, 0));
    assert_eq!(stage.sent(), [Command::Repeat(Repeat::List)]);
    let level = stage.sound.level().unwrap();
    assert!(level.volume == 0.7 && level.muted);
    // Seen at once, before anything was reported.
    let shown = stage.lent(|models| models.sound.unwrap());
    assert!(shown.volume == 0.7 && shown.muted);
}

#[test]
fn a_change_from_outside_shows() {
    let mut stage = Stage::new();
    assert!(stage.woken.load(Ordering::SeqCst) > 0);
    stage.sound.turn(SoundLevel {
        volume: 0.1,
        muted: false,
    });
    assert!(stage.part.heard(stage.now.get()));
    assert_eq!(stage.lent(|models| models.sound.unwrap().volume), 0.1);
    stage.sound.put_output(None);
    stage.part.heard(stage.now.get());
    stage.show();
    assert!(stage.lent(|models| models.sound.is_none() && models.around.output.is_none()));
}

#[test]
fn scrubbing_asks_once_and_never_jumps_back() {
    let mut stage = Stage::new();
    stage.show();
    let to = |to_ms| MediaEffect::Scrub {
        session: SONG,
        to_ms,
    };
    stage.ask(to(50_000));
    stage.ask(to(90_000));
    assert_eq!((stage.position(), stage.sent().len()), (90_000, 0));
    stage.ask(MediaEffect::Seek {
        session: SONG,
        to_ms: 120_000,
    });
    let position_ms = 120_000;
    assert_eq!(stage.sent(), [Command::Seek { position_ms }]);
    // The player still reports where it was before.
    stage.wait(200);
    stage.tell(MediaEvent::Update(Update::Timeline {
        id: SONG,
        timeline: TimelineReading {
            start_ms: 0,
            end_ms: 200_000,
            min_seek_ms: 0,
            max_seek_ms: 200_000,
            position_ms: 10_400,
            age_ms: 0,
        },
    }));
    assert!(stage.position() >= 120_000);
}

#[test]
fn a_drag_that_is_called_off_asks_nothing() {
    let mut stage = Stage::new();
    stage.show();
    let before = stage.position();
    stage.ask(MediaEffect::Scrub {
        session: SONG,
        to_ms: 90_000,
    });
    stage.ask(MediaEffect::ScrubCancel);
    assert_eq!((stage.position(), stage.sent().len()), (before, 0));
}

#[test]
fn a_picked_player_stays_until_it_is_picked_again() {
    let mut stage = Stage::new();
    stage.show();
    let current = |stage: &Stage| {
        stage.lent(|models| {
            let name = models.media_app.unwrap().name.to_owned();
            (models.media.unwrap().current().unwrap().id(), name)
        })
    };
    assert_eq!(current(&stage), (SONG, "Spotify".to_owned()));
    stage.ask(MediaEffect::Choose(TALK));
    stage.show();
    assert_eq!(current(&stage), (TALK, "Microsoft Edge".to_owned()));
    stage.ask(MediaEffect::Choose(TALK));
    stage.show();
    assert_eq!(current(&stage).0, SONG);
    let names = stage.lent(|models| {
        let players = models.around.players.iter();
        players
            .map(|player| player.name.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(names, ["Spotify", "Microsoft Edge"]);
}

#[test]
fn it_listens_only_while_a_page_shows_the_bars() {
    let mut stage = Stage::new();
    assert_eq!(stage.listening.bands(), None);
    stage.show();
    assert_eq!(stage.listening.bands(), Some(SPECTRUM_BANDS));
    stage.without_icons();
    let bars = vec![0.5; SPECTRUM_BANDS];
    stage.listening.play(&bars);
    assert!(stage.part.heard(stage.now.get()));
    assert_eq!(
        stage.lent(|models| models.waveform.map(<[f32]>::to_vec)),
        Some(bars.clone())
    );
    // The same again is no reason to draw.
    stage.listening.play(&bars);
    assert!(!stage.part.heard(stage.now.get()));

    stage.follow(&[Want::Waveform]);
    assert_eq!(stage.listening.bands(), Some(WAVE_BANDS));
    assert!(stage.lent(|models| models.waveform.is_none()));
    stage.follow(&[Want::Players]);
    assert_eq!(stage.listening.bands(), None);
}

#[test]
fn another_output_is_listened_to_anew_and_news_from_before_is_ignored() {
    let mut stage = Stage::new();
    stage.show();
    stage.listening.play(&[0.5; SPECTRUM_BANDS]);
    stage
        .sound
        .tell(Change::Devices(DeviceEvent::DefaultOutput));
    let lost = windows::Win32::Foundation::E_FAIL;
    stage.listening.tell(Capture::Lost(lost.into()));
    stage.part.heard(stage.now.get());
    stage.show();
    assert_eq!(stage.listening.starts(), 2);
    assert_eq!(stage.trouble(), None);
    assert!(stage.lent(|models| models.waveform.is_none()));
}

#[test]
fn what_goes_wrong_is_said_and_goes_away() {
    let mut stage = Stage::new();
    stage.listening.fail_with(Some(Deaf(5)));
    stage.show();
    assert_eq!(stage.trouble(), Some(Deaf(5).sentence(Lang::En)));
    // It is not tried again at every frame.
    stage.show();
    assert_eq!(stage.listening.starts(), 1);
    let due = stage.part.due().unwrap();
    stage.wait(due - stage.now.get());
    assert!(stage.show());
    assert_eq!((stage.trouble(), stage.part.due()), (None, None));

    stage.players.refuse_commands(true);
    let effect = Effect::Media {
        session: SONG,
        command: Command::Next,
    };
    stage.part.carry_out(&effect, PANEL, stage.now.get());
    assert!(stage.part.heard(stage.now.get()));
    assert!(stage.trouble().is_some());
    stage.sound.fail_with(Some(SoundError::Output(5)));
    stage
        .part
        .carry_out(&Effect::SetVolume(0.9), PANEL, stage.now.get());
    let said = SoundError::Output(5).sentence(Lang::En);
    assert_eq!(stage.trouble(), Some(said));
    assert_eq!(stage.lent(|models| models.sound.unwrap().volume), 0.4);
}

#[test]
fn players_that_cannot_be_seen_can_be_tried_again() {
    let mut stage = Stage::new();
    stage.players.fail_with(Some(Unwatched(5)));
    stage.ask(MediaEffect::Retry);
    stage.show();
    let blind = |stage: &Stage| {
        stage.lent(|models| (models.around.blind, models.media.unwrap().sessions().len()))
    };
    assert_eq!(blind(&stage), (true, 0));
    assert_eq!(stage.trouble(), Some(Unwatched(5).sentence(Lang::En)));
    stage.players.fail_with(None);
    stage.ask(MediaEffect::Retry);
    stage.tell(session(SONG, "Spotify.exe", "Song", Status::Playing));
    assert_eq!(blind(&stage), (false, 1));
}

/// Waits for a thread of the part, with an end to it.
fn until(stage: &mut Stage, done: impl Fn(&Stage) -> bool) {
    let limit = Instant::now() + Duration::from_secs(20);
    while !done(stage) {
        assert!(Instant::now() < limit, "nothing came in");
        std::thread::sleep(Duration::from_millis(5));
        stage.part.heard(stage.now.get());
    }
}

#[test]
fn the_picture_is_asked_for_once_unpacked_and_let_go_of() {
    let mut stage = Stage::new();
    stage.show();
    stage.show();
    let calls = stage.players.calls();
    let asked = calls
        .iter()
        .filter(|call| matches!(call, Call::Artwork(..)));
    assert_eq!(asked.collect::<Vec<_>>(), [&Call::Artwork(SONG, COVER)]);
    assert!(stage.lent(|models| matches!(models.artwork, Picture::Loading)));
    let file = {
        let codec = Codec::new().unwrap();
        let mut writer = codec.writer(4, 4).unwrap();
        writer.rows(&[9, 9, 9, 255].repeat(16)).unwrap();
        writer.finish().unwrap()
    };
    let arrived = |bytes| MediaEvent::Artwork {
        session: SONG,
        artwork: COVER,
        bytes,
    };
    stage.tell(arrived(file));
    until(&mut stage, |stage| {
        stage.lent(|models| matches!(models.artwork, Picture::Ready(_)))
    });
    stage.part.release();
    assert!(stage.lent(|models| matches!(models.artwork, Picture::Missing)));
    // Back on screen it is asked for again; this time it is no picture.
    stage.show();
    stage.tell(arrived(b"nonsense".to_vec()));
    until(&mut stage, |stage| {
        stage.lent(|models| matches!(models.artwork, Picture::Missing))
    });
}

#[test]
fn a_picture_never_shows_with_another_track() {
    let mut stage = Stage::new();
    stage.show();
    assert!(stage.lent(|models| matches!(models.artwork, Picture::Loading)));
    // A page that asks for no picture; meanwhile the next track starts.
    stage.follow(&[Want::Players]);
    assert!(stage.lent(|models| matches!(models.artwork, Picture::Loading)));
    stage.tell(MediaEvent::Update(Update::Track {
        id: SONG,
        track: Track {
            title: "Next song".to_owned(),
            artwork: Some(ArtworkId(8)),
            ..Track::default()
        },
    }));
    stage.follow(&[Want::Players]);
    assert!(stage.lent(|models| matches!(models.artwork, Picture::Missing)));
}

#[test]
fn off_screen_nothing_is_kept_going() {
    let mut stage = Stage::new();
    stage.show();
    assert_eq!(
        stage
            .lent(|models| models.around.output.map(str::to_owned))
            .unwrap(),
        "Speakers"
    );
    stage.part.release();
    stage.follow(&[]);
    assert_eq!(stage.listening.bands(), None);
    assert_eq!(
        stage.players.calls().last(),
        Some(&Call::TimelineEvents(false))
    );
    assert!(stage.lent(|models| models.around.players.is_empty() && models.media_app.is_none()));
    // The players and the volume are still followed, for the small notch.
    assert!(stage.players.is_watched() && stage.sound.is_watched());
    stage.part.stop();
    assert!(!stage.players.is_watched() && !stage.sound.is_watched());
}
