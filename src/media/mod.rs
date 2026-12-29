//! Media: what other apps play, and how the panel shows and steers it.
//!
//! Pure models. [`Media`] holds the sessions as the platform reports them
//! and answers what the panel shows: the current session, its track and
//! controls, and its position at any moment. The host passes the time in
//! with every call.

pub mod controls;
pub mod gestures;
pub mod model;
pub mod report;
pub mod timeline;

pub use controls::{Command, Control, Controls, Repeat};
pub use model::{Change, Media, Scrub, Session};
pub use report::{ArtworkId, Kind, Playback, SessionId, Snapshot, Status, Track, Update};
pub use timeline::{Motion, Timeline, TimelineReading};
