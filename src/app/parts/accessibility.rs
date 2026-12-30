//! What a screen reader finds on the panel. What it needs sits in
//! `src/accessibility` and `src/platform/automation`.
//!
//! Not connected: it starts nothing yet.

use super::{Part, Start, With};
use crate::platform::window::WindowId;

pub struct Accessibility;

impl Accessibility {
    pub fn connect(_: &mut Start<'_>) -> Self {
        Self
    }

    /// A screen reader asks what is on the panel, with the two values of
    /// its message. Without an answer Windows says what it knows.
    pub fn object(
        &mut self,
        _window: WindowId,
        _wparam: usize,
        _lparam: isize,
        _: &mut With<'_>,
    ) -> Option<isize> {
        None
    }

    /// Has a screen reader say this.
    pub fn announce(&mut self, _words: &str, _: &mut With<'_>) {}
}

impl Part for Accessibility {}
