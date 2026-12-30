//! The apps that play something: what they play, and telling them to
//! pause, skip or seek.
//!
//! Windows sits behind [`Players`]. A test profile gets the fake, so no
//! test ever stops the music of the user or reads what it is.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemPlayers;

use super::{ArtworkId, Command, SessionId};
pub use crate::platform::media_sessions::MediaEvent;
use crate::strings::{Lang, Text};

/// Told of everything that happens, on a thread of its own. It must hand
/// the event on and return.
pub type Notify = Box<dyn Fn(MediaEvent) + Send>;

/// The players could not be watched. Holds the code Windows gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unwatched(pub i32);

impl Unwatched {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        Text::MediaUnavailable.with_code(lang, Some(self.0))
    }
}

/// What an event has to tell the user. `None` for one that is not a
/// failure: it shows in what the panel draws.
pub fn sentence(event: &MediaEvent, lang: Lang) -> Option<String> {
    match event {
        MediaEvent::Refused { .. } => Some(Text::MediaRefused.get(lang).to_owned()),
        MediaEvent::Unavailable(error) => Some(Unwatched(error.code().0).sentence(lang)),
        // A track without its picture shows the icon of its app.
        MediaEvent::ArtworkUnavailable { .. }
        | MediaEvent::Update(_)
        | MediaEvent::Ready
        | MediaEvent::Artwork { .. } => None,
    }
}

/// What the app asks of the apps that play something. Until
/// [`Players::watch`] was called, and after [`Players::stop`], nothing is
/// known of them and nothing is asked of them.
pub trait Players {
    /// Starts telling `notify` what plays, beginning with what plays now.
    fn watch(&mut self, notify: Notify) -> Result<(), Unwatched>;
    /// Ends that. When it returns, `notify` is not called again.
    fn stop(&mut self);
    /// Asks a player to do something. One that does not do it is reported
    /// as [`MediaEvent::Refused`]. Only for something the user did.
    fn send(&self, session: SessionId, command: Command);
    /// Asks for the picture of a track. The answer is an event.
    fn request_artwork(&self, session: SessionId, artwork: ArtworkId);
    /// Turns reports of the position on or off; they start on. Off while
    /// nothing shows a position.
    fn set_timeline_events(&self, listen: bool);
}

#[cfg(test)]
mod tests;
