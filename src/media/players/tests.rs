//! The port, driven through its fake. The real one is a manual check.

use std::sync::mpsc;

use super::fake::{Call, FakePlayers};
use super::*;

const PLAYER: SessionId = SessionId(1);

fn watched(scene: &FakePlayers) -> (Box<dyn Players>, mpsc::Receiver<MediaEvent>) {
    let mut players: Box<dyn Players> = Box::new(scene.clone());
    let (sender, events) = mpsc::channel();
    let notify = move |event| {
        let _ = sender.send(event);
    };
    players.watch(Box::new(notify)).unwrap();
    (players, events)
}

#[test]
fn a_player_is_told_what_to_do_and_what_it_says_comes_back() {
    let scene = FakePlayers::new();
    let (mut players, events) = watched(&scene);
    scene.tell(MediaEvent::Ready);
    players.send(PLAYER, Command::Next);
    players.request_artwork(PLAYER, ArtworkId(4));
    players.set_timeline_events(false);
    players.stop();
    scene.tell(MediaEvent::Ready);

    // The second one came after the end.
    assert_eq!(events.iter().count(), 1);
    assert!(!scene.is_watched());
    let calls = [
        Call::Watch,
        Call::Send(PLAYER, Command::Next),
        Call::Artwork(PLAYER, ArtworkId(4)),
        Call::TimelineEvents(false),
        Call::Stop,
    ];
    assert_eq!(scene.calls(), calls);
}

#[test]
fn a_player_that_refuses_is_reported_in_a_sentence() {
    let scene = FakePlayers::new();
    let (players, events) = watched(&scene);
    scene.refuse_commands(true);
    players.send(PLAYER, Command::Pause);
    let refused = events.try_recv().unwrap();
    for lang in Lang::ALL {
        assert!(sentence(&refused, lang).unwrap().ends_with('.'));
        assert_eq!(sentence(&MediaEvent::Ready, lang), None);
    }
}

#[test]
fn players_that_cannot_be_watched_say_so() {
    let scene = FakePlayers::new();
    let mut players = scene.clone();
    scene.fail_with(Some(Unwatched(-2_147_024_891)));
    let failure = players.watch(Box::new(|_| {})).unwrap_err();
    assert!(!scene.is_watched());
    for lang in Lang::ALL {
        let sentence = failure.sentence(lang);
        assert!(sentence.ends_with("(0x80070005)"), "{sentence}");
    }
}
