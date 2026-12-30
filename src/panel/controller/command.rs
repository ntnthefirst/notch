//! What the controller asks of the window.

use crate::geometry::Point;
use crate::panel::presenter::Frame;
use crate::reveal::Timer;
use crate::settings::pages::Page;

/// The timers of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerId {
    /// A wait of the reveal rules. It fires once.
    Reveal(Timer),
    /// The next frame of an animation. It repeats until stopped.
    Frame,
    /// The moment what stands on the panel changes by itself. It fires once.
    Content,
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
    /// Show this page on the panel, which is open or opens next.
    ShowPage(Page),
    /// The middle button was clicked at this point of the shell.
    MiddleClick(Point),
    /// The panel is going away: a keyboard it borrowed has to go back.
    ReturnKeyboard,
    /// The pointer rests on the edge: the panel may come out next.
    ComingOut,
}
