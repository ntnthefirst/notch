//! What the media page is lent beside the models every page can look at.

use crate::appicons::Tile;
use crate::live_view::View;
use crate::media::SessionId;
use crate::platform::px::PxSize;

/// The player of a session: the name of its app, and its tile for a side
/// of [`PLAYER_TILE`](crate::theme::media_page::PLAYER_TILE).
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub session: SessionId,
    pub name: String,
    pub tile: Tile,
}

/// The picture of the window that plays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Live<'a> {
    /// There is no window worth watching.
    #[default]
    None,
    /// There is one, and the user can ask for it.
    Offered,
    /// It shows: how the user looks at it, and the size of the window.
    Shown { view: View, source: PxSize },
    /// It was asked for and cannot be shown. A short sentence says why.
    Failed(&'a str),
}

impl Live<'_> {
    /// Whether the page keeps the frame for it.
    pub const fn is_open(&self) -> bool {
        matches!(self, Self::Shown { .. } | Self::Failed(_))
    }
}

/// What only the media page shows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around<'a> {
    /// The player of every session, in the order of the media model.
    pub players: &'a [Player],
    /// The output that plays, as Windows calls it. `None` on a PC without
    /// one, empty when Windows gives no name.
    pub output: Option<&'a str>,
    /// A short sentence about something that just went wrong.
    pub trouble: Option<&'a str>,
    /// Whether that is the reason there is nothing to show, so that
    /// trying again is the way out.
    pub blind: bool,
    pub live: Live<'a>,
}
