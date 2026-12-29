//! Decides from a snapshot whether the panel has to stay out of the way.
//! Pure: no Windows calls.

use super::snapshot::{Snapshot, UserState, Window, WindowId};

/// Why the panel has to stay out of the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A window fills the monitor of the panel: a video, a game, a
    /// browser in full-screen mode, a slide show.
    App,
    /// A program has the monitor of the panel to itself.
    Exclusive,
    /// The presentation settings of Windows are on.
    Presentation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Clear,
    FullScreen(Reason),
}

impl Verdict {
    pub const fn is_full_screen(self) -> bool {
        matches!(self, Self::FullScreen(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub verdict: Verdict,
    /// The window that fills the monitor of the panel, to look at again
    /// next time: it stays full-screen while the user works elsewhere.
    pub hold: Option<WindowId>,
}

/// Whether something is full-screen on the monitor of the panel.
pub fn decide(snapshot: &Snapshot) -> Decision {
    let (covering, hold) = covering(snapshot);
    let verdict = match (snapshot.user, covering) {
        // Presenting is a state of the whole computer, whatever is in
        // front and wherever.
        (UserState::Presentation, _) => Verdict::FullScreen(Reason::Presentation),
        (_, Some(reason)) => Verdict::FullScreen(reason),
        (_, None) => Verdict::Clear,
    };
    Decision { verdict, hold }
}

/// The app that covers the monitor of the panel, if one does, and the
/// window to remember it by.
fn covering(snapshot: &Snapshot) -> (Option<Reason>, Option<WindowId>) {
    let monitor = &snapshot.panel_monitor;
    let exclusive = snapshot.user == UserState::Exclusive;
    let reason = if exclusive {
        Reason::Exclusive
    } else {
        Reason::App
    };
    let held = snapshot
        .held
        .as_ref()
        .filter(|window| window.counts() && window.fills(monitor));
    let front = snapshot
        .foreground
        .as_ref()
        .filter(|window| window.counts());
    match (front, held) {
        (Some(front), _) if front.fills(monitor) => (Some(reason), Some(front.id)),
        // A program that has the screen to itself does not always report
        // a size that matches the monitor.
        (Some(front), _) if exclusive && front.monitor == *monitor => {
            (Some(Reason::Exclusive), Some(front.id))
        }
        // Another window came to the front on this monitor, so it lies
        // over whatever filled the monitor. A dialog of that very window
        // is no reason to come out.
        (Some(front), Some(held)) if front.monitor == *monitor => {
            if belongs_to(front, held) {
                (Some(Reason::App), Some(held.id))
            } else {
                (None, None)
            }
        }
        // The user works on another monitor, or looks at the desktop or
        // the taskbar: what filled this monitor still does.
        (_, Some(held)) => (Some(Reason::App), Some(held.id)),
        (_, None) => (None, None),
    }
}

/// Whether `window` is `main` or one of the windows it owns.
fn belongs_to(window: &Window, main: &Window) -> bool {
    window.root == main.id || window.root == main.root
}

#[cfg(test)]
mod tests;
