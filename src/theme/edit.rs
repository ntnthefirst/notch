//! Limits of text fields: how much undo remembers.

/// Steps a field can take back at most. Typing counts per word, so this is
/// a few hundred words.
pub const UNDO_MAX_STEPS: usize = 200;

/// Bytes all undo steps of one field may take together. Twice the size of
/// the largest note, so that replacing a whole note can still be undone.
pub const UNDO_MAX_BYTES: usize = 2 * 1024 * 1024;
