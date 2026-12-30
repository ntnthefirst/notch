//! The live view of another window: how far it zooms, and in what steps.

/// How far the view zooms in, as a multiple of the size at which all of
/// the window fits. Enough to fill the frame with a video that takes a
/// fifth of its window.
pub const ZOOM_MAX: f32 = 6.0;

/// What one notch of the wheel and one press of a button zoom by.
pub const ZOOM_NOTCH: f32 = 1.2;
pub const ZOOM_PRESS: f32 = 1.5;

/// What one press of an arrow key moves the view by, as a share of the
/// frame.
pub const PAN_PRESS: f32 = 0.15;

/// A zoom this close to the size that fits counts as that size, so the
/// way back out always ends there.
pub const ZOOM_SLACK: f32 = 0.01;
