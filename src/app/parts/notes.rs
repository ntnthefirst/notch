//! The notes. The app behind it is [`NotesApp`](crate::app::notes::NotesApp).
//!
//! Not connected: it starts nothing yet.

use super::{Lends, Nothing, Part, Start, With};
use crate::pages::NotesEffect;
use crate::shelf::targets::Action;

pub struct Notes;

impl Notes {
    pub fn connect(_: &mut Start<'_>) -> Self {
        Self
    }

    /// What only the notes ask for. What comes back from that, such as text
    /// for the clipboard, goes out with [`Ask::Do`](super::Ask::Do).
    pub fn carry_out(&mut self, _: NotesEffect, _: &mut With<'_>) {}

    /// Makes a note of a text. Returns whether the panel is to open on the
    /// notes.
    pub fn take(&mut self, _: Action, _: &mut With<'_>) -> bool {
        false
    }

    /// Whether text has somewhere to go. Asked before it is taken.
    pub fn takes_text(&self) -> bool {
        false
    }
}

impl Part for Notes {}

impl Lends for Notes {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}
