//! Limits and timing of call detection.

use super::clock::MINUTE_MS;
use super::kit::{ICON, RADIUS_ROW, SPACE_TIGHT, SPACE_WIDE};
use super::pages::{PAGE_WIDTH, ZONE_GAP};

/// Most records of device use that are read per device and per kind of
/// app.
pub const USAGE_RECORDS_MAX: usize = 512;
/// Most open windows that are looked at.
pub const WINDOWS_MAX: usize = 1_024;
/// Longest window title that is read, in UTF-16 units. Enough to find the
/// name of a meeting service in it.
pub const WINDOW_TITLE_MAX_UNITS: usize = 512;

/// Windows writes the start or the end of device use as several values.
/// After the first one changed, the rest gets this long to land before
/// the records are read.
pub const USAGE_SETTLE_MS: u32 = 50;

/// A record of device use that says "in use" since more than this long
/// before Windows started was left open by a crash. The margin allows for
/// a clock that was corrected in the meantime.
pub const RESTART_MARGIN_MS: u64 = 5 * MINUTE_MS;

/// Widest picture of the camera mirror that is kept, in pixels: twice the
/// place it is shown in is plenty.
pub const MIRROR_WIDTH_MAX: u32 = 640;
/// How long the camera thread waits between two looks for a new frame.
pub const MIRROR_FRAME_MS: u64 = 33;

/// The calls page, in DIPs: the call on the left, a picture in the
/// middle, the microphone and camera on the right. The picture is 16:9 and
/// as high as the page.
pub const ABOUT_WIDTH: f32 = 176.0;
pub const PICTURE_WIDTH: f32 = 270.0;
pub const PICTURE_RADIUS: f32 = RADIUS_ROW;
/// The mark before the line that says a call is going on.
pub const MARK: f32 = ICON;
/// Free space between the rows about the call, and between the block of
/// the microphone and that of the camera.
pub const ABOUT_GAP: f32 = SPACE_TIGHT;
pub const DEVICE_GAP: f32 = SPACE_WIDE;
/// The most lines a sentence about something that failed runs to.
pub const TROUBLE_LINES: u32 = 3;
/// What that leaves on the right for the microphone and the camera.
pub const DEVICES_WIDTH: f32 = PAGE_WIDTH - ABOUT_WIDTH - PICTURE_WIDTH - 4.0 * ZONE_GAP;
