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

/// What one notch of a mouse wheel reports.
pub const WHEEL_NOTCH: i32 = 120;

/// Sideways distance, in DIPs, a drag on the small notch must cover to
/// change track.
pub const SWIPE_DISTANCE: f32 = 40.0;
/// A swipe must go this many times further sideways than up or down, so
/// dragging the notch up to tuck it away never changes track.
pub const SWIPE_DOMINANCE: f32 = 1.5;
/// Sideways scrolling, in wheel units, that changes track.
pub const SWIPE_WHEEL_DISTANCE: i32 = WHEEL_NOTCH;
/// Sideways scrolling this long after the last counts as a new swipe. A
/// touchpad keeps sending while the scroll coasts; that tail must not
/// skip a second track.
pub const SWIPE_WHEEL_GAP_MS: u64 = 250;

/// Volume change for one notch of the wheel at a calm pace.
pub const VOLUME_STEP: f32 = 0.02;
/// The volume moves in steps of this size, so it lands on whole percents.
pub const VOLUME_GRAIN: f32 = 0.01;
/// Scrolling faster than this many notches per second makes each notch
/// count for more.
pub const VOLUME_BOOST_FROM: f32 = 6.0;
/// From this many notches per second each notch counts for the most.
pub const VOLUME_BOOST_FULL: f32 = 24.0;
/// How many times a notch counts at full speed.
pub const VOLUME_BOOST_MAX: f32 = 3.0;
/// Scrolling this long after the last starts at a calm pace again.
pub const VOLUME_SCROLL_GAP_MS: u64 = 300;
/// Two scroll events closer together than this count as this far apart,
/// so a burst in one instant does not read as an endless pace.
pub const VOLUME_SCROLL_INTERVAL_MIN_MS: u64 = 4;
