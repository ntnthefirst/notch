//! The real players: the media sessions Windows keeps for its own media
//! controls.

use windows::core::Error;

use super::{ArtworkId, Command, Notify, Players, SessionId, Unwatched};
use crate::platform::media_sessions::MediaSessions;

/// The players of this PC. Making it asks nothing.
#[derive(Default)]
pub struct SystemPlayers {
    sessions: Option<MediaSessions>,
}

impl Players for SystemPlayers {
    fn watch(&mut self, notify: Notify) -> Result<(), Unwatched> {
        self.stop();
        let sessions = MediaSessions::watch(notify);
        let sessions = sessions.map_err(|error| Unwatched(Error::from(error).code().0))?;
        self.sessions = Some(sessions);
        Ok(())
    }

    fn stop(&mut self) {
        // Dropping it waits for its thread.
        self.sessions = None;
    }

    fn send(&self, session: SessionId, command: Command) {
        if let Some(sessions) = &self.sessions {
            sessions.send(session, command);
        }
    }

    fn request_artwork(&self, session: SessionId, artwork: ArtworkId) {
        if let Some(sessions) = &self.sessions {
            sessions.request_artwork(session, artwork);
        }
    }

    fn set_timeline_events(&self, listen: bool) {
        if let Some(sessions) = &self.sessions {
            sessions.set_timeline_events(listen);
        }
    }
}
