//! Asking servers on the internet for data, for whoever in the app needs
//! it: the data source of a widget, a calendar somebody subscribed to.
//!
//! The rules, each kept by a different part of this module:
//!
//! - [`HttpsUrl`] is the only address the app will use. It is `https`, it
//!   carries no user name or password, and it points at the public
//!   internet, never at this computer or the user's network.
//! - [`Fetcher`] is the one thing that touches the network. It sends no
//!   cookies and no credentials and follows no redirect itself. The real
//!   one lives in [`crate::platform::http`]; tests and the test profile
//!   get the scripted one, which contacts nobody.
//! - [`follow`] asks once, follows a few redirects by hand, and holds each
//!   new address to the same rules before anything is sent to it.
//!
//! Nothing here knows what an answer means. Whoever asks reads the status
//! and the body.

mod fetch;
#[cfg(any(test, feature = "dev"))]
pub mod testing;
mod url;

pub use fetch::{FetchError, Fetcher, FollowError, Request, Response, follow};
pub use url::{HttpsUrl, Purpose, UrlError, is_public};
