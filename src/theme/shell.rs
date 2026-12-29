//! The silhouette of the notch, in DIPs.

/// Body of the small notch that shows after a reveal.
pub const SMALL_WIDTH: f32 = 208.0;
pub const SMALL_HEIGHT: f32 = 32.0;
pub const SMALL_CORNER: f32 = 12.0;
/// Radius of the concave curve that joins the body to the screen edge.
pub const SMALL_SHOULDER: f32 = 8.0;

/// Body of the open panel.
pub const OPEN_WIDTH: f32 = 720.0;
pub const OPEN_HEIGHT: f32 = 208.0;
pub const OPEN_CORNER: f32 = 28.0;
/// The shoulders grow with the panel. At the radius of the small notch
/// they all but vanish beside corners this large, and the open panel
/// reads as a plain box hung from the edge.
pub const OPEN_SHOULDER: f32 = 16.0;

/// How far a smoothed corner reaches along each edge, as a multiple of its
/// radius. `1.0` is a plain circular arc; larger values ease the curvature
/// in more gradually.
pub const CORNER_REACH: f32 = 1.5;
