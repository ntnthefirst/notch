//! What the media page asks for beside the commands every page can send:
//! see [`Effect::Media`](crate::pages::Effect::Media).

use crate::live_view::View;
use crate::media::SessionId;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaEffect {
    /// Show this player and steer it. Asked again for the one the user
    /// chose, it goes back to following whatever plays.
    Choose(SessionId),
    /// The timeline is held at this place. The player hears nothing yet.
    Scrub {
        session: SessionId,
        to_ms: u64,
    },
    /// Go to this place: the timeline was let go there, or a key moved
    /// along it.
    Seek {
        session: SessionId,
        to_ms: u64,
    },
    /// The timeline is let go without going anywhere.
    ScrubCancel,
    /// Let the user pick another output.
    ChooseOutput,
    /// Look again at what plays and at the sound, after that failed.
    Retry,
    /// Show the window that plays this, live, as soon as the page is
    /// there. Asked for from another place than the page.
    SmallScreen(SessionId),
    /// Show the window that plays, live, in the frame of the page.
    WatchLive,
    StopLive,
    /// Look at that window like this.
    LookAt(View),
}
