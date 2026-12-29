//! The media sessions of other apps, as Windows collects them for its own
//! media controls (`GlobalSystemMediaTransportControlsSessionManager`).
//!
//! One background thread owns every Windows object. It sleeps until a
//! session reports something, reads what changed and hands it to the
//! owner as plain data. Nothing is polled, and a session that reports
//! nothing costs nothing.

use std::fmt;
use std::io;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use crate::media::{ArtworkId, Command, SessionId, Update};

mod hooks;
mod read;
#[cfg(test)]
mod tests;
mod worker;

/// What the watcher tells its owner.
pub enum MediaEvent {
    /// Something for [`crate::media::Media::apply`]. Every session that
    /// already exists is reported as added right after the start.
    Update(Update),
    /// Every session that existed at the start has been reported.
    Ready,
    /// The picture that was asked for, as the app stored it: most often
    /// a PNG or JPEG file.
    Artwork {
        session: SessionId,
        artwork: ArtworkId,
        bytes: Vec<u8>,
    },
    /// The picture is gone, too large, or the track has moved on.
    ArtworkUnavailable {
        session: SessionId,
        artwork: ArtworkId,
    },
    /// The app did not carry out a command, or its session is gone.
    Refused {
        session: SessionId,
        command: Command,
    },
    /// Windows gave no access to media sessions. Nothing more will come.
    Unavailable(windows::core::Error),
}

impl fmt::Debug for MediaEvent {
    /// Names what happened and to which session, never what plays: the
    /// words and pictures of a track have no place in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Update(update) => write!(f, "Update({:?})", update.session()),
            Self::Ready => f.write_str("Ready"),
            Self::Artwork { session, bytes, .. } => {
                write!(f, "Artwork({session:?}, {} bytes)", bytes.len())
            }
            Self::ArtworkUnavailable { session, .. } => {
                write!(f, "ArtworkUnavailable({session:?})")
            }
            Self::Refused { session, command } => {
                write!(f, "Refused({session:?}, {:?})", command.control())
            }
            Self::Unavailable(error) => write!(f, "Unavailable({:#010x})", error.code().0),
        }
    }
}

/// A note in the worker's inbox.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Request {
    /// The list of sessions changed.
    Sessions,
    /// Windows picked another session as its current one.
    Current,
    Properties(SessionId),
    Playback(SessionId),
    Timeline(SessionId),
    Command(SessionId, Command),
    Artwork(SessionId, ArtworkId),
    TimelineEvents(bool),
    Stop,
}

impl Request {
    /// Whether this only says that something should be read again. Two
    /// of those in a row mean the same as one; two commands do not.
    const fn is_note(self) -> bool {
        matches!(
            self,
            Self::Sessions
                | Self::Current
                | Self::Properties(_)
                | Self::Playback(_)
                | Self::Timeline(_)
        )
    }
}

/// Watches the media sessions for as long as it lives. Dropping it takes
/// every handler off again and ends its thread.
pub struct MediaSessions {
    inbox: Sender<Request>,
    thread: Option<JoinHandle<()>>,
}

impl MediaSessions {
    /// Starts watching. `notify` is called on the watcher's own thread,
    /// first with every session that already exists; it must hand the
    /// event on quickly, for example into a channel followed by a message
    /// to the window, and never wait for the thread that owns the watcher.
    ///
    /// Fails only when no thread can be started. When Windows refuses
    /// access to media sessions, `notify` gets [`MediaEvent::Unavailable`].
    pub fn watch(notify: impl Fn(MediaEvent) + Send + 'static) -> io::Result<Self> {
        let (inbox, requests) = mpsc::channel();
        let for_hooks = inbox.clone();
        let thread = thread::Builder::new()
            .name("media-sessions".to_owned())
            .spawn(move || worker::run(requests, for_hooks, Box::new(notify)))?;
        Ok(Self {
            inbox,
            thread: Some(thread),
        })
    }

    /// Asks a session to do something. Returns at once; a command the app
    /// does not carry out comes back as [`MediaEvent::Refused`].
    pub fn send(&self, session: SessionId, command: Command) {
        self.post(Request::Command(session, command));
    }

    /// Asks for the bytes of a picture named in a track. The answer comes
    /// as [`MediaEvent::Artwork`] or [`MediaEvent::ArtworkUnavailable`].
    pub fn request_artwork(&self, session: SessionId, artwork: ArtworkId) {
        self.post(Request::Artwork(session, artwork));
    }

    /// Turns timeline reports on or off; they start on. Apps send them as
    /// often as once a second while they play, so turn them off while
    /// nothing shows a position. Turning them on reports every timeline
    /// afresh.
    pub fn set_timeline_events(&self, listen: bool) {
        self.post(Request::TimelineEvents(listen));
    }

    fn post(&self, request: Request) {
        // The worker ends early only when Windows gave no access; then
        // the owner has been told and there is nobody to ask.
        let _ = self.inbox.send(request);
    }
}

impl Drop for MediaSessions {
    fn drop(&mut self) {
        self.post(Request::Stop);
        if let Some(thread) = self.thread.take() {
            // A worker that panicked has nothing left to clean up.
            let _ = thread.join();
        }
    }
}
