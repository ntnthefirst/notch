//! The call that is going on, the microphone and the mirror. The app
//! behind it is [`CallsApp`](crate::app::calls::CallsApp).
//!
//! Not connected: it starts nothing yet.

use super::{Lends, Nothing, Part, Start, With};
use crate::calls::mirror::Camera;
use crate::live_view::LiveView;
use crate::pages::Effect;
use crate::sound::Sound;

pub struct Tools {
    pub sound: Box<dyn Sound>,
    pub live_view: Box<dyn LiveView>,
    pub camera: Box<dyn Camera>,
}

pub struct Calls;

impl Calls {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    /// What only the calls page asks for.
    pub fn carry_out(&mut self, _: &Effect, _: &mut With<'_>) {}
}

impl Calls {
    /// Whether the user shares a screen, during which nothing shows that
    /// nobody asked for. Windows does not say so: see `docs/limits.md`.
    pub fn shares_screen(&self) -> bool {
        false
    }
}

impl Part for Calls {}

impl Lends for Calls {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}
