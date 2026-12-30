//! The pages of the open panel, what the small notch shows, and the host
//! that draws both and takes their input.
//!
//! A page draws itself with the kit in the rectangle it is given, from
//! models it is lent for the frame, and answers what the user does with
//! [`Effect`]s: plain data the app carries out later. It never calls
//! Windows. The [`Host`] owns the pages, their order, the strip they are
//! swiped along, the page switcher and the keyboard between them: the
//! window has it draw the small notch or the open panel and hands it the
//! input. `docs/pages.md` is the guide to building a page.

pub mod context;
pub mod format;
pub mod layout;
pub mod smart;
pub mod text;

pub use context::{AppMark, CalendarState, Context, Models, Sound, Wall};
