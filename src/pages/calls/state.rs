//! What the calls page is lent besides the call itself, and what it asks
//! for.

use std::sync::Arc;

use crate::calls::NotRaised;
use crate::calls::mirror::CameraError;
use crate::calls::port::Unread;
use crate::live_view::NotShown;
use crate::platform::bitmap::Pixels;
use crate::sound::SoundError;
use crate::strings::Lang;

/// What the calls page asks for. Going back to the call is
/// [`Effect::ShowApp`](crate::pages::Effect::ShowApp), and the mirror is
/// [`Want::Camera`](crate::pages::Want::Camera).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallsEffect {
    /// Mute the microphone in every app, or let it be heard again.
    MuteMicrophone(bool),
}

/// Something about a call that did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallTrouble {
    /// Whether there is a call cannot be told.
    Unread(Unread),
    Raise(NotRaised),
    Microphone(SoundError),
}

impl CallTrouble {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        match self {
            Self::Unread(unread) => unread.sentence(lang),
            Self::Raise(reason) => reason.sentence(lang).to_owned(),
            Self::Microphone(error) => error.sentence(lang),
        }
    }
}

/// The microphone, the camera and what went wrong, as the app has them.
#[derive(Clone, Copy, Debug, Default)]
pub struct CallsState<'a> {
    /// Whether the microphone is muted. `None` when there is none.
    pub microphone: Option<bool>,
    /// The newest picture of the camera, once one came in.
    pub mirror: Option<&'a Arc<Pixels>>,
    pub camera_trouble: Option<CameraError>,
    pub trouble: Option<CallTrouble>,
    /// Why the window of the call has no live picture.
    pub picture_trouble: Option<NotShown>,
}
