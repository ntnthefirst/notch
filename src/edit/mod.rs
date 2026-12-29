//! The text editing model behind every text field: notes, search fields,
//! calendar entry.
//!
//! An [`Editor`] holds a text with a caret and a selection, and knows
//! everything a keystroke can do to them. It draws nothing and touches
//! neither the clipboard nor the keyboard: the Windows side translates
//! keys into the calls here, hands in what was pasted, takes out what was
//! cut or copied, and draws what the queries describe.
//!
//! Every position is a byte offset into the UTF-8 text, and always lies
//! between two characters as a reader sees them (see [`cluster`]). A
//! renderer that counts in UTF-16 converts with [`units`].
//!
//! Types that hold text keep it out of their `Debug` output, so what was
//! typed cannot reach a log or an error message by accident.

mod change;
mod clean;
pub mod cluster;
mod compose;
mod editor;
mod history;
pub mod lines;
mod marks;
mod motion;
pub mod units;
mod word;

#[cfg(test)]
mod tests;

pub use editor::Editor;
pub use motion::Motion;

/// Whether a field holds one line or several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A search field or a title: no line breaks, ever. Line breaks in
    /// pasted text become spaces.
    SingleLine,
    /// A note: Enter starts a new line.
    MultiLine,
}
