//! The file shelf: how much it keeps.

/// Files the shelf keeps at most. A shelf is for a handful of things in
/// passing; past this it is a folder, and Explorer is better at those.
pub const MAX_ITEMS: usize = 500;
