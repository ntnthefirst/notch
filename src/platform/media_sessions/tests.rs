//! Read-only: these tests list what plays on this machine and never send
//! a command. They pass with no session at all, and they never print
//! what a session plays.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use super::*;
use crate::media::{Media, Repeat, Session};

const PATIENCE: Duration = Duration::from_secs(20);

/// Waits for the next event that `wanted` picks out. `None` when the
/// watcher has nothing more to say or takes too long.
fn wait_for<T>(
    events: &Receiver<MediaEvent>,
    mut wanted: impl FnMut(MediaEvent) -> Option<T>,
) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let found = wanted(events.recv_timeout(left).ok()?);
        if found.is_some() {
            return found;
        }
    }
}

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

/// Takes in everything the watcher reports at its start. `None` when
/// this machine gives no access to media sessions.
fn listed(events: &Receiver<MediaEvent>) -> Option<Media> {
    let mut media = Media::new();
    let mut unavailable = false;
    let ready = wait_for(events, |event| match event {
        MediaEvent::Update(update) => {
            media.apply(update, 0);
            None
        }
        MediaEvent::Ready => Some(()),
        MediaEvent::Unavailable(_) => {
            unavailable = true;
            Some(())
        }
        // Nothing was asked for yet.
        _ => panic!("an answer without a question"),
    });
    assert!(ready.is_some(), "the watcher never got ready");
    (!unavailable).then_some(media)
}

#[test]
fn watching_lists_the_sessions_and_stops_cleanly() {
    let (sender, events) = mpsc::channel();
    let watcher = MediaSessions::watch(move |event| {
        let _ = sender.send(event);
    })
    .unwrap();
    let Some(media) = listed(&events) else {
        // Nothing to list on this machine.
        return;
    };

    let ids: Vec<_> = media.sessions().iter().map(Session::id).collect();
    for (index, id) in ids.iter().enumerate() {
        assert!(!ids[..index].contains(id), "two sessions share an id");
    }
    assert_eq!(media.current().is_some(), !ids.is_empty());

    // Pictures are read on request only. Reading one changes nothing.
    let pictures: Vec<_> = media
        .sessions()
        .iter()
        .filter_map(|session| Some((session.id(), session.track().artwork?)))
        .collect();
    for (session, artwork) in pictures {
        watcher.request_artwork(session, artwork);
        let answered = wait_for(&events, |event| match event {
            MediaEvent::Artwork { bytes, .. } => Some(!bytes.is_empty()),
            MediaEvent::ArtworkUnavailable { .. } => Some(true),
            _ => None,
        });
        assert_eq!(answered, Some(true));
    }

    // Listening and not listening to timelines are both harmless.
    watcher.set_timeline_events(false);
    watcher.set_timeline_events(true);
    drop(watcher);
    // The watcher is gone: its side of the channel is closed, and no
    // command was ever sent, so none can have been refused.
    assert!(
        events
            .iter()
            .all(|event| !matches!(event, MediaEvent::Refused { .. }))
    );
}

#[test]
fn a_watcher_dropped_at_once_stops_at_once() {
    for _ in 0..3 {
        let watcher = MediaSessions::watch(|_| {}).unwrap();
        drop(watcher);
    }
}
