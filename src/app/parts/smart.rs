//! What the notch learns and offers by itself: the counters of habits,
//! and offers that fit the app in front.
//!
//! Not connected: it starts nothing yet.

use crate::smart::front::Front;
use std::sync::Arc;

use super::{Part, Start};

pub struct Tools {
    pub front: Arc<dyn Front>,
}

pub struct Smart;

impl Smart {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }
}

impl Part for Smart {}
