//! What the controller asks of the window.

use crate::panel::gesture::{Gesture, Sideways};
use crate::panel::intents::{MediaIntent, PageIntent};
use crate::panel::presenter::Frame;
use crate::reveal::{Target, Timer};

/// The timers of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerId {
    /// A wait of the reveal rules. It fires once.
    Reveal(Timer),
    /// The next frame of an animation. It repeats until stopped.
    Frame,
    /// The next look at the cursor. It repeats until stopped.
    Poll,
}

/// Something the window has to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Start this timer, replacing it when it already runs.
    StartTimer(TimerId, u32),
    StopTimer(TimerId),
    /// Start or stop receiving the reports of the mouse.
    ListenRaw(bool),
    /// Put this frame on screen, showing the window when it is hidden.
    Present(Frame),
    /// Take the window off the screen and free what drawing needed.
    Hide,
    /// Keep the pointer while a button is down, or let it go.
    Capture(bool),
    Page(PageIntent),
    Media(MediaIntent),
    /// The panel is going away: a keyboard it borrowed has to go back.
    ReturnKeyboard,
    /// The pointer rests on the edge: the panel may come out next.
    ComingOut,
}

impl Command {
    /// What a turn of the wheel or a slide of the fingers asks for. On the
    /// small notch that is for the music, on the open panel for the pages.
    pub(super) fn for_wheel(shown: Target, gesture: Gesture) -> Option<Self> {
        Some(match (shown, gesture) {
            (Target::Small, Gesture::Swipe(Sideways::Next)) => Self::Media(MediaIntent::NextTrack),
            (Target::Small, Gesture::Swipe(Sideways::Previous)) => {
                Self::Media(MediaIntent::PreviousTrack)
            }
            (Target::Small, Gesture::Scroll(steps)) => Self::Media(MediaIntent::VolumeStep(steps)),
            (Target::Open, Gesture::Swipe(Sideways::Next)) => Self::Page(PageIntent::Next),
            (Target::Open, Gesture::Swipe(Sideways::Previous)) => Self::Page(PageIntent::Previous),
            _ => return None,
        })
    }
}
