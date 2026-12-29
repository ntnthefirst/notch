//! The optional data source of a widget: JSON fetched over `https`.
//!
//! [`HttpsUrl`] is the only address the app will use. It is `https`, it
//! carries no user name or password, and it points at the public internet,
//! never at this computer or the user's network.

mod url;

pub use url::{HttpsUrl, Purpose, UrlError, is_public};
