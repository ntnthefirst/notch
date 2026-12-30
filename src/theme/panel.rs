//! The window of the panel: where it sits, how it follows the pointer, and
//! how often it looks and draws. Sizes are in DIPs, times in milliseconds.

use super::{Color, shell};

/// Free space around the open panel inside its window, so that a spring
/// which overshoots is not cut off at the border of the window. A multiple
/// of four keeps the shell on whole pixels at every scaling Windows offers.
pub const STAGE_MARGIN: f32 = 16.0;

/// What a frame starts from: nothing, so the desktop shows through and
/// clicks pass wherever the shell is not drawn.
pub const CLEAR: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

/// What the edge is filled with while something is dragged to it: as good
/// as nothing to the eye, and just enough for Windows to find the window
/// there. A drag passes through whatever is fully see-through.
pub const CATCH: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 2.0 / 255.0,
};

/// How deep the strip along the top of the screen is that counts as the
/// edge. A cursor pushed against the top sits in its first row of pixels.
pub const EDGE_DEPTH: f32 = 2.0;

/// How wide that strip is, around the middle of the screen: as wide as the
/// notch that comes out of it.
pub const EDGE_WIDTH: f32 = shell::SMALL_WIDTH;

/// How often the position of the cursor is read while the mouse is in use.
/// Reading it is cheap, and this often is soon enough: a push only counts
/// once the cursor has rested on the edge for longer than this.
pub const CURSOR_POLL_MS: u32 = 40;

/// After this long without the cursor moving, reading it stops altogether
/// until the mouse reports something again.
pub const CURSOR_IDLE_MS: u32 = 2000;

/// Time between two frames of an animation. Windows does not deliver
/// timers faster than this.
pub const FRAME_MS: u32 = 10;

/// How far the pointer may travel between pressing and releasing a button
/// for that to still be a click and not a drag.
pub const CLICK_SLOP: f32 = 4.0;

/// One notch of a mouse wheel, in the units Windows reports. A touchpad
/// reports many small parts of this.
pub const WHEEL_NOTCH: i32 = 120;

/// A pause this long ends a scroll: what was left of a part-turned notch
/// is forgotten.
pub const WHEEL_PAUSE_MS: u32 = 400;

/// How far two fingers have to slide sideways, or a wheel has to tilt, to
/// count as a swipe.
pub const SWIPE_DISTANCE: i32 = 120;

/// A sideways slide keeps reporting while the fingers coast. Only after a
/// pause this long does the next report start a new swipe.
pub const SWIPE_PAUSE_MS: u32 = 180;

/// How long a second start of the app keeps looking for the window of the
/// first, which may still be starting itself.
pub const SECOND_START_WAIT_MS: u64 = 1000;

/// Time between two of those looks.
pub const SECOND_START_RETRY_MS: u64 = 50;
