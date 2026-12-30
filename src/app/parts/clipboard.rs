//! The clipboard history. The app behind it is
//! [`ClipboardApp`](crate::app::clipboard::ClipboardApp).
//!
//! Not connected: it starts nothing yet.

use super::{Lends, Nothing, Part, Start, With};
use crate::clipboard::port::Port;
use crate::pages::ClipEffect;
use crate::pages::effect::Copied;
use crate::shelf::carry::DragEnd;

pub struct Tools {
    pub port: Box<dyn Port>,
}

pub struct Clipboard;

impl Clipboard {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    pub fn carry_out(&mut self, _: ClipEffect, _: &mut With<'_>) {}

    /// Puts a text of any page on the clipboard.
    pub fn copy_text(&mut self, _: &Copied, _: &mut With<'_>) {}

    /// Hands the text on the clipboard to the field that has the keyboard,
    /// with [`Ask::Type`](super::Ask::Type).
    pub fn paste_text(&mut self, _: &mut With<'_>) {}

    /// A text that was dragged out of the panel has landed, or not.
    pub fn dragged_out(&mut self, _: DragEnd, _: &mut With<'_>) {}
}

impl Part for Clipboard {}

impl Lends for Clipboard {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}
