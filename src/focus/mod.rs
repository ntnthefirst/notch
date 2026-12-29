//! Focus and the countdown timer.
//!
//! Pure models: the host passes the time in with every call, shows what
//! they return and acts on it. [`Countdown`] is the plain timer on the
//! system page.

pub mod countdown;
pub mod held;
pub mod nudge;

pub use countdown::{Countdown, Phase};
pub use held::{Held, HeldNotification};
pub use nudge::{Nudge, NudgeRules, Nudger};
