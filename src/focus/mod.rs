//! The countdown timer.
//!
//! A pure model: the host passes the time in with every call, shows what
//! it returns and acts on it. [`Countdown`] is the plain timer on the
//! system page.

pub mod countdown;

pub use countdown::{Countdown, Phase};
