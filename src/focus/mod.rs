//! Focus sessions and the countdown timer.
//!
//! Pure models: the host passes the time in with every call, shows what
//! they return and acts on it. [`Session`] is a focus session with its
//! progress ring, held notifications, gentle nudges and summary.
//! [`Countdown`] is the plain timer on the system page.

pub mod countdown;
pub mod held;
pub mod nudge;
pub mod session;

pub use countdown::{Countdown, Phase};
pub use held::{Held, HeldNotification};
pub use nudge::{Nudge, NudgeRules, Nudger};
pub use session::{Ended, Session, Stat, StatValue, Summary};
