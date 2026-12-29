//! The optional data source of a widget: JSON fetched over `https`.
//!
//! The rules, each kept by a different part of this module:
//!
//! - [`HttpsUrl`] is the only address the app will use. It is `https`, it
//!   carries no user name or password, and it points at the public
//!   internet, never at this computer or the user's network.
//! - [`fetch`] asks once, follows a few redirects by hand, and holds each
//!   new address to the same rules. The answer has a size limit and must be
//!   JSON.
//! - [`Fetcher`] is the one thing that touches the network. It sends no
//!   cookies and no credentials and follows no redirect itself. The real
//!   one lives in [`crate::platform::http`]; tests use a fake.
//! - [`Schedule`] decides when a source may be asked again: never more
//!   often than its interval, and less and less often while it fails.
//! - [`Worker`] keeps all of this off the thread that draws.

mod fetch;
mod schedule;
mod url;
mod worker;

pub use fetch::{FetchError, Fetcher, Request, Response, SourceError, fetch};
pub use schedule::Schedule;
pub use url::{HttpsUrl, Purpose, UrlError, is_public};
pub use worker::{Job, Outcome, Worker};
