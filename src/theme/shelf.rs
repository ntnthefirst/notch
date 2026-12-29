//! The file shelf: how much it keeps, and its drop targets.

/// Files the shelf keeps at most. A shelf is for a handful of things in
/// passing; past this it is a folder, and Explorer is better at those.
pub const MAX_ITEMS: usize = 500;

/// Space between two drop targets, in DIPs.
pub const TARGET_GAP: f32 = 12.0;
