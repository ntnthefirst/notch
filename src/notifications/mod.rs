//! Notifications from every app, as Windows collects them.
//!
//! Nothing here touches Windows. [`Center`] groups what Windows lists by
//! app for the page; the host passes the list in. [`pump`] keeps that list
//! coming from a [`Source`], which the platform layer implements. [`inbox`]
//! is where the app gets it. Nothing is written to disk.

pub mod inbox;
pub mod item;
pub mod launch;
pub mod model;
pub mod pump;
pub mod watch;

pub use item::{Content, Notification, app_key};
pub use launch::OpenError;
pub use model::{Arrival, Center, Focus, Group, Line, Lines};
pub use pump::{Pump, Source, Update, Watcher};
pub use watch::{Access, Demand, ListenError, Watch};
