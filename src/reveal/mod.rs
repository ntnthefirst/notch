//! Decides whether the panel is hidden, a small notch, or open.
//!
//! [`Reveal`] is a pure state machine. The host feeds it every [`Event`]
//! together with the current time, and carries out the [`Effect`]s it gets
//! back. The machine reads no clock and owns no timer: when it needs one it
//! asks for it by name, and the host answers with [`Event::TimerFired`].
//!
//! The rules:
//! - Hidden: pushing against the top edge reveals the small notch, touching
//!   it does not. Upward raw mouse movement adds up while the pointer rests
//!   on the edge and is forgotten when it leaves. Resting there long enough
//!   reveals it too, and much sooner while a file is dragged. A click at the
//!   edge is meant for the window below, so it calls the reveal off until
//!   the pointer has left the edge.
//! - Small: resting on the notch or clicking it opens the panel. Leaving it
//!   hides it after a delay, unless the mode is always visible.
//! - Open: leaving closes to small after a delay, and coming back in time
//!   cancels that. While the panel has keyboard focus it stays open.
//! - Tucked away by an upward drag or the toggle hotkey: nothing shows and
//!   the edge is ignored until the hotkey brings the notch back. A request
//!   for a page still opens the panel, which then goes back into hiding.
//! - A full-screen app in front suppresses everything. When it ends, the
//!   earlier state returns and the rules above take over again.
//! - A panel shown by a hotkey or a request waits a while for the pointer
//!   to arrive before its absence counts as leaving.
//! - Closed by the user, the panel does not open again under a pointer that
//!   just stayed where it was.
//! - A notice brings the small notch out and keeps it there until it has
//!   been seen. It never brings back a panel that was put away.
//!
//! What the host has to do:
//! - Show [`Reveal::target`] after creating the machine, then follow every
//!   [`Effect::Show`].
//! - Report the pointer [`Zone`] whenever it changes, and once more when a
//!   full-screen app goes away.
//! - Run each timer once. [`Effect::StartTimer`] for a pending timer
//!   replaces it, and a cancelled timer stays silent. A stray or early
//!   [`Event::TimerFired`] does no harm: the machine checks the time.
//! - Register for raw mouse input after `ListenRaw(true)` and unregister
//!   after `ListenRaw(false)`, so it costs nothing the rest of the time.
//! - Give keyboard focus back when the target drops to hidden while the
//!   panel holds it, and report that with [`Event::Focus`].
//!
//! Every threshold and delay is in [`crate::theme::reveal`].

mod event;
mod machine;
mod push;

#[cfg(test)]
mod tests;

pub use event::{Effect, Event, Mode, Moment, State, Target, Timer, Zone};
pub use machine::Reveal;
