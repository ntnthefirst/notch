//! Tuning of media: the timeline, the gestures on the small notch and the
//! waveform.

use super::clock::SECOND_MS;

/// A playback speed closer to zero than this is taken for a field the app
/// left empty.
pub const RATE_MIN: f64 = 0.01;
/// No app plays faster than this, forwards or backwards.
pub const RATE_MAX: f64 = 16.0;

/// After a seek the shown position follows the request this long, unless
/// the app confirms it sooner. It covers reports that were already on
/// their way when the user let go.
pub const SEEK_SETTLE_MS: u64 = 2 * SECOND_MS;
/// A reported position this close to the requested one confirms a seek.
pub const SEEK_CONFIRM_WITHIN_MS: u64 = 1_500;
/// A report that moves the shown position by no more than this only
/// confirms it, and is no reason to draw.
pub const POSITION_JITTER_MS: u64 = 200;
/// A timeline reported at most this long before a track change already
/// belongs to the new track; an older one is dropped with the old track.
pub const TRACK_TIMELINE_FRESH_MS: u64 = SECOND_MS;
