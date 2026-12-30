//! The parts that need no session. Nothing here watches what plays on
//! this machine: that is a manual check.

use super::*;
use crate::media::Repeat;

#[test]
fn notes_are_told_apart_from_commands() {
    let id = SessionId(1);
    let notes = [
        Request::Sessions,
        Request::Current,
        Request::Properties(id),
        Request::Playback(id),
        Request::Timeline(id),
    ];
    assert!(notes.into_iter().all(Request::is_note));
    let orders = [
        Request::Command(id, Command::Next),
        Request::Command(id, Command::Repeat(Repeat::Off)),
        Request::Artwork(id, ArtworkId(1)),
        Request::TimelineEvents(true),
        Request::Stop,
    ];
    assert!(!orders.into_iter().any(Request::is_note));
}

#[test]
fn an_event_in_a_log_says_nothing_of_what_plays() {
    let secret = "a title nobody should read";
    let track = crate::media::Track {
        title: secret.to_owned(),
        ..Default::default()
    };
    let update = MediaEvent::Update(Update::Track {
        id: SessionId(3),
        track,
    });
    let artwork = MediaEvent::Artwork {
        session: SessionId(3),
        artwork: ArtworkId(9),
        bytes: secret.as_bytes().to_vec(),
    };
    let refused = MediaEvent::Refused {
        session: SessionId(3),
        command: Command::Seek { position_ms: 5 },
    };
    assert_eq!(format!("{update:?}"), "Update(Some(SessionId(3)))");
    assert_eq!(format!("{artwork:?}"), "Artwork(SessionId(3), 26 bytes)");
    assert_eq!(format!("{refused:?}"), "Refused(SessionId(3), Seek)");
    assert_eq!(format!("{:?}", MediaEvent::Ready), "Ready");
}
