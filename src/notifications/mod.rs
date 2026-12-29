//! Notifications from every app, as Windows collects them.
//!
//! Nothing here touches Windows. [`Center`] groups what Windows lists by
//! app for the page; the host passes the list in. Nothing is written to
//! disk.

pub mod item;
pub mod model;

pub use item::{Content, Notification, app_key};
pub use model::{Arrival, Center, Focus, Group, Line, Lines};
