//! The parts of the running app: what the pages show and ask for, each kept
//! and carried out by one part that knows nothing of the others.
//!
//! A part is one file here. It is the thin layer between the run loop and
//! the feature behind it, which sits in `src/app` and is tested on its own.
//! Every part has the same shape:
//!
//! - `Tools`: exactly the ports it owns. [`tools`] fills them.
//! - `connect(Tools, &mut Start)`: makes it.
//! - [`Lends`]: what it lends the pages for one frame.
//! - A method for each kind of [`Effect`](crate::pages::Effect) it carries
//!   out, which [`Set::carry_out`] calls. That match names every effect.
//! - [`Part`]: when it is called besides that. All of it on the thread of
//!   the window, and never while another part is at work.
//!
//! What a part wants of the rest of the app it asks through [`With`]. How
//! a frame and an input go, who owns what, and how to connect a part is in
//! `docs/wiring.md`.
//!
//! | Part | |
//! |---|---|
//! | [`home`] | connected |
//! | [`media`] | connected |
//! | [`calendar`] | connected |
//! | [`tray`] | connected |
//! | [`clipboard`] | connected |
//! | [`notes`] | connected |
//! | [`calls`] | connected |
//! | [`notifications`] | connected |
//! | [`focus`] | connected |
//! | [`ai`] | connected |
//! | [`widgets`] | connected |
//! | [`settings`] | connected |
//! | [`smart`] | connected |
//! | [`accessibility`] | connected |
//! | [`mail`] | connected |
//! | [`updates`] | connected |
//! | [`glass`] | connected, and not a [`Part`]: it draws the panel |
//!
//! A part that is not connected starts nothing, keeps its ports unused and
//! lends nothing, so its page shows what it shows when nothing is there.

pub mod accessibility;
pub mod ai;
pub mod calendar;
pub mod calls;
pub mod clipboard;
pub mod focus;
pub mod glass;
pub mod home;
pub mod mail;
pub mod media;
pub mod neighbours;
pub mod notes;
pub mod notifications;
mod offer;
mod route;
mod set;
pub mod settings;
pub mod smart;
pub mod tools;
pub mod tray;
pub mod updates;
pub mod widgets;
mod with;

pub use set::{Lent, Set};
pub use with::{Ask, Moment, Start, Wake, With};

use crate::pages::Models;

/// Which part, as the number that goes with its wakes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Name {
    Home,
    Media,
    Calendar,
    Tray,
    Clipboard,
    Notes,
    Calls,
    Notifications,
    Focus,
    Ai,
    Widgets,
    Settings,
    Smart,
    Accessibility,
    Mail,
    Updates,
}

impl Name {
    pub const ALL: [Self; 16] = [
        Self::Home,
        Self::Media,
        Self::Calendar,
        Self::Tray,
        Self::Clipboard,
        Self::Notes,
        Self::Calls,
        Self::Notifications,
        Self::Focus,
        Self::Ai,
        Self::Widgets,
        Self::Settings,
        Self::Smart,
        Self::Accessibility,
        Self::Mail,
        Self::Updates,
    ];

    pub const fn number(self) -> usize {
        self as usize
    }

    pub fn of(number: usize) -> Option<Self> {
        Self::ALL.get(number).copied()
    }
}

/// Something that every part may care about has changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// The settings of Notch: [`With::settings`].
    Settings,
    /// The colours, the text size, the zone or the clock of Windows:
    /// [`With::look`] and [`With::now`].
    Windows,
    /// Battery saver went on or off: [`With::saving`].
    Saving,
    /// A tool or another helper asked something, and has its answer.
    Answered,
    /// The PC was asleep until now.
    Awake,
}

/// When a part is called, besides the effects that are for it. Everything
/// has a default that does nothing.
///
/// After any of these [`Part::follow`] is called, and [`Part::due`] asked.
pub trait Part {
    /// A worker of this part called its [`Wake`]: take in what it has.
    fn heard(&mut self, _with: &mut With<'_>) {}

    /// Something was drawn, done or heard. [`With::wants`] says what the
    /// pages on screen want now: start and stop sources by it. Called
    /// often, so it returns at once when nothing changed for this part.
    fn follow(&mut self, _with: &mut With<'_>) {}

    /// When there is something to do though nothing happens, on the clock
    /// of [`Moment::ms`]. One timer serves all parts and is set to the
    /// earliest of these; without any there is no timer.
    fn due(&self) -> Option<u64> {
        None
    }

    /// The time [`Part::due`] gave has come.
    fn tick(&mut self, _with: &mut With<'_>) {}

    /// The panel starts to open. The window the user works in still has
    /// the keyboard.
    fn opening(&mut self, _with: &mut With<'_>) {}

    /// A frame is on screen: [`With::scene`]. For what lies on top of the
    /// panel, which goes where [`With::seat`] says.
    fn drawn(&mut self, _with: &mut With<'_>) {}

    /// The open panel is about to shrink: because it closes, or for a
    /// moment while it springs into place.
    fn closing(&mut self, _with: &mut With<'_>) {}

    /// The panel is gone from the screen: let go of everything that is
    /// only for looking at.
    fn hidden(&mut self, _with: &mut With<'_>) {}

    fn changed(&mut self, _what: Changed, _with: &mut With<'_>) {}

    /// The app ends, or Windows does, and then the process is gone as soon
    /// as this returns. Write what is not written and stop every thread.
    /// The part is not called again.
    fn close(&mut self) {}
}

/// What a part lends for one frame, ready to be put in the models.
pub trait Lend {
    fn fill<'a>(&'a self, models: &mut Models<'a>);
}

/// What a part lends that has nothing to lend.
pub struct Nothing;

impl Lend for Nothing {
    fn fill<'a>(&'a self, _: &mut Models<'a>) {}
}

/// A part that lends something. Whatever has to be worked out for it goes
/// in `Lent`, which lives as long as the frame.
pub trait Lends {
    type Lent<'a>: Lend
    where
        Self: 'a;

    fn lend(&self) -> Self::Lent<'_>;
}
