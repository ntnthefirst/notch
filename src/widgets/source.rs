//! The optional data source of a widget: JSON fetched over `https`.
//!
//! The network itself is [`crate::net`]: the only kind of address the app
//! will use, the one thing that sends a request, and the redirects that
//! are followed by hand. What this module adds for widgets:
//!
//! - [`fetch`] asks a source once, within the limits of a widget. The
//!   answer has a size limit and must be JSON.
//! - [`Schedule`] decides when a source may be asked again: never more
//!   often than its interval, and less and less often while it fails.
//! - [`Worker`] keeps all of this off the thread that draws.

mod fetch;
mod schedule;
mod worker;

pub use fetch::{SourceError, fetch};
pub use schedule::Schedule;
pub use worker::{Job, Outcome, Worker};
