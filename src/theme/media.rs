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

/// Largest album picture that is read, in bytes. Anything bigger is not
/// a thumbnail.
pub const ARTWORK_MAX_BYTES: u64 = 8 * 1024 * 1024;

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

/// How often the bars of the waveform are handed on while they move, in
/// milliseconds: about thirty times a second. Without sound, this is
/// also how often they are brought down.
pub const WAVE_FRAME_MS: u32 = 33;
/// How much sound Windows keeps ready for the waveform, in milliseconds.
/// Room enough for a thread that is kept waiting.
pub const WAVE_BUFFER_MS: u32 = 200;

/// Bars in the waveform on the small notch.
pub const WAVE_BANDS: usize = 6;
/// Most bars any waveform has.
pub const WAVE_BANDS_MAX: usize = 32;
/// Pitch of the lowest and the highest bar, in hertz.
pub const WAVE_LOW_HZ: f64 = 90.0;
pub const WAVE_HIGH_HZ: f64 = 7_000.0;
/// The bars take in sound in pieces of this length, in milliseconds.
pub const WAVE_BLOCK_MS: f64 = 10.0;
/// How fast the sound of a band is followed up and down. The drawing adds
/// its own slower fall, which is what keeps the bars calm.
pub const WAVE_ATTACK_MS: f64 = 35.0;
pub const WAVE_RELEASE_MS: f64 = 200.0;
/// How fast the loudest moment of the song is forgotten. A quiet passage
/// looks quiet against it, and grows back slowly.
pub const WAVE_GAIN_RELEASE_MS: f64 = 12_000.0;
/// How many decibels below that loudest moment the bars are down.
pub const WAVE_LOUDNESS_DB: f64 = 30.0;
/// A band this many decibels below the loudest band shows nothing.
pub const WAVE_SHARE_DB: f64 = 30.0;
/// Each bar is measured against the range its own band had of late. A new
/// top or bottom is taken quickly, and forgotten slowly.
pub const WAVE_RANGE_REACH_MS: f64 = 40.0;
pub const WAVE_FLOOR_RISE_MS: f64 = 600.0;
pub const WAVE_CEILING_FALL_MS: f64 = 2_500.0;
/// The range never counts as narrower than this, in decibels, so a steady
/// sound stays around the middle instead of jumping about.
pub const WAVE_RANGE_MIN_DB: f64 = 12.0;
/// Bar height at the bottom of its range. The top is full height.
pub const WAVE_LOW: f64 = 0.15;
/// Sound below the first level, in decibels of full scale, shows nothing,
/// and from the second on it shows in full. A faint hiss stays small.
pub const WAVE_SILENT_DB: f64 = -80.0;
pub const WAVE_AUDIBLE_DB: f64 = -55.0;
/// How much of each neighbouring band a bar takes on.
pub const WAVE_SPREAD: f64 = 0.12;
/// The loudest moment never counts as fainter than this, as a share of full
/// scale, so a faint hiss is not stretched.
pub const WAVE_FLOOR: f64 = 0.004;
/// A bar lower than this share of the full height shows nothing at all.
pub const WAVE_LEVEL_MIN: f64 = 0.02;
/// Each octave up is lifted by two to this power. Music holds less energy
/// in its high notes; without the lift the right-hand bars would barely
/// move.
pub const WAVE_TILT: f64 = 0.35;

/// How much lower the outermost bar is drawn than one in the middle.
pub const WAVE_EDGE_DIP: f32 = 0.18;
/// How quickly a drawn bar follows what was heard, up and down: the angular
/// frequency of a critically damped spring, per second.
pub const WAVE_RISE_SPEED: f32 = 28.0;
pub const WAVE_FALL_SPEED: f32 = 11.0;
/// How often the bars are drawn while they move, in seconds. At the pace of
/// the display they would cost more than a small notch may.
pub const WAVE_DRAW_S: f64 = 0.033;
