//! Media: what other apps play, and how the panel shows and steers it.
//!
//! Pure models. [`Media`] holds the sessions as the platform reports them
//! and answers what the panel shows: the current session, its track and
//! controls, and its position at any moment. [`Gestures`] maps input on
//! the small notch to track, volume and mute. [`Waveform`] turns the sound
//! that plays into a few calm bars. The host passes the time in with
//! every call. The apps themselves are behind [`players`], and the sound
//! they make is behind [`listening`].
//!
//! Nothing in here logs, and the `Debug` output of a track leaves out its
//! title, artist and album.

pub mod controls;
pub mod gestures;
pub mod listening;
pub mod model;
pub mod players;
pub mod report;
pub mod source;
pub mod timeline;
pub mod waveform;

pub use controls::{Command, Control, Controls, Repeat};
pub use gestures::Gestures;
pub use model::{Change, Media, Scrub, Session};
pub use report::{ArtworkId, Kind, Playback, SessionId, Snapshot, Status, Track, Update};
pub use timeline::{Motion, Timeline, TimelineReading};
pub use waveform::{PcmFormat, SampleFormat, Waveform};
