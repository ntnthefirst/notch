//! When the panel shows, opens and goes away again.
//!
//! Times are in milliseconds. Raw mouse movement is in the device's own
//! units: the counts a mouse reports before Windows applies pointer speed.

/// Upward raw movement against the top edge that reveals the notch.
pub const PUSH_THRESHOLD: f32 = 100.0;

/// Upward movement is ignored for this long after the cursor reaches the
/// edge. It is the tail of the movement that brought the cursor there, not a
/// push, and counting it would reveal the notch on a mere touch.
pub const PUSH_SETTLE_MS: u32 = 80;

/// How fast a push that is not kept up fades, in raw units per second, so
/// slow drift against the edge never adds up to a push.
pub const PUSH_LEAK_PER_SECOND: f32 = 200.0;

/// Resting on the edge this long reveals the notch without a push.
pub const DWELL_MS: u32 = 900;

/// The same while a file is being dragged: the intent is clear, and pushing
/// with a file in hand is awkward.
pub const DRAG_DWELL_MS: u32 = 150;

/// Resting on the small notch this long opens it.
pub const REST_MS: u32 = 250;

/// The same while a file is being dragged.
pub const DRAG_REST_MS: u32 = 150;

/// How long the open panel waits after the pointer left before it closes to
/// the small notch.
pub const CLOSE_MS: u32 = 400;

/// How long the small notch waits after the pointer left before it hides.
pub const HIDE_MS: u32 = 700;

/// How long a panel that was shown on request, by a hotkey for example,
/// waits for the pointer to arrive before the two delays above apply.
pub const LINGER_MS: u32 = 3000;

/// Upward drag on the notch, in DIPs, that tucks it away.
pub const TUCK_DRAG: f32 = 24.0;
