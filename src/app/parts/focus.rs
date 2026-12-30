//! Focus sessions, the timer and the system page. The app behind it is
//! [`FocusPart`](crate::app::focus::FocusPart).
//!
//! Not connected: it starts nothing yet.

use crate::appicons::system::MakeFetch;
use crate::opener::Opener;
use crate::pages::Effect;
use crate::smart::front::Front;
use crate::sound::Sound;
use crate::system::dimmer::Dimmer;
use crate::system::installed::Installed;
use crate::system::meters::Meters;
use std::sync::Arc;

use super::{Lends, Nothing, Part, Start, With};

pub struct Tools {
    pub dimmer: Box<dyn Dimmer>,
    pub meters: Box<dyn Meters>,
    pub installed: Arc<dyn Installed>,
    pub opener: Arc<dyn Opener>,
    pub front: Arc<dyn Front>,
    pub icons: Arc<MakeFetch>,
    pub sound: Box<dyn Sound>,
}

pub struct Focus;

impl Focus {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    /// What only the focus and system page asks for.
    pub fn carry_out(&mut self, _: &Effect, _: &mut With<'_>) {}

    /// Sets or mutes the volume from the system page. Returns whether it
    /// was done here; the media part does it otherwise.
    pub fn volume(&mut self, _: &Effect, _: &mut With<'_>) -> bool {
        false
    }

    /// Whether a focus session is going on, during which nothing shows
    /// that nobody asked for.
    pub fn is_running(&self, _now_ms: u64) -> bool {
        false
    }
}

impl Part for Focus {}

impl Lends for Focus {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}
