//! What the notifications page is lent, and what it asks for.

use crate::appicons::Tile;
use crate::notifications::{Center, ListenError, OpenError};
use crate::settings::notifications::MutedApp;
use crate::strings::Lang;

/// What the notifications page asks for. Apps are named by the key of
/// their group, see [`app_key`](crate::notifications::app_key).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotificationsEffect {
    /// Ask Windows whether notifications may be read. Only ever from the
    /// button: Windows may put a question on screen.
    Ask,
    /// Open the app with this app user model id.
    Open(String),
    Mute {
        app: String,
        muted: bool,
    },
    /// Take the notifications of an app off the page.
    Clear(String),
    HideContent(bool),
}

/// Something about notifications that did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationsTrouble {
    Read(ListenError),
    Open(OpenError),
}

impl NotificationsTrouble {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        match self {
            Self::Read(error) => error.sentence(lang),
            Self::Open(error) => error.sentence(lang),
        }
    }
}

/// The notifications as the app has them.
#[derive(Clone, Copy, Debug)]
pub struct NotificationsState<'a> {
    /// Why there is no list at all.
    pub problem: Option<ListenError>,
    /// The first list is still on its way.
    pub loading: bool,
    pub center: &'a Center,
    /// The tile of the app of each group, by its key.
    pub tiles: &'a [(String, Tile)],
    pub muted: &'a [MutedApp],
    pub trouble: Option<NotificationsTrouble>,
}
