//! What the panel owes someone who uses it through a screen reader, the
//! keyboard or an unsteady pointer.

/// The smallest side, in DIPs, of something the pointer can use. This is
/// the minimum target size of WCAG 2.2 (success criterion 2.5.8).
pub const TARGET_MIN: f32 = 24.0;

/// Edges that lie closer together than this, in DIPs, count as the same
/// edge: positions are snapped to pixels, so a half can go either way.
pub const EDGE_SLACK: f32 = 0.5;

/// The level a screen reader is given for the header of a section. The
/// name of the page is the level above it.
pub const HEADING_LEVEL: u8 = 2;

/// When more children of one element than this change their name or what
/// they hold in a single frame, a screen reader is told once that the
/// element has new content, not once for every child: a list that is
/// filled again is one event, however long it is.
pub const SIBLING_CHANGES_MOST: usize = 3;

/// When more places than this change what is inside them in a single
/// frame, a screen reader is told once that the whole panel has changed.
pub const STRUCTURE_CHANGES_MOST: usize = 4;

/// Announcements that wait to be said. When a page asks for more before
/// the next frame, the oldest are dropped: only news is worth saying.
pub const ANNOUNCEMENTS_MOST: usize = 3;

/// Requests of other programs that wait for the panel to carry them out.
/// A panel that is this far behind refuses the next one.
pub const REQUESTS_MOST: usize = 32;

/// The longest text, in UTF-16 units, another program may put into a
/// field. Longer text is refused, not cut short.
pub const TEXT_SET_MOST: usize = 16 * 1024;
