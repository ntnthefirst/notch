//! The tray: kept files, conversions and sending to a phone. The app
//! behind it is [`TrayApp`](crate::app::tray::TrayApp).
//!
//! Not connected: it starts nothing yet.

use crate::children::Children;
use crate::opener::Opener;
use crate::pages::TrayEffect;
use crate::phone::sharing::Sharing;
use crate::shelf::carry::DragEnd;
use crate::shelf::targets::Action;
use std::sync::Arc;

use super::{Lends, Nothing, Part, Start, With};

pub struct Tools {
    pub opener: Arc<dyn Opener>,
    pub children: Arc<dyn Children>,
    pub sharing: Box<dyn Sharing>,
}

pub struct Tray;

impl Tray {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    pub fn carry_out(&mut self, _: TrayEffect, _: &mut With<'_>) {}

    /// Keeps, converts or sends files. Returns whether the panel is to open
    /// on the tray.
    pub fn take(&mut self, _: Action, _: &mut With<'_>) -> bool {
        false
    }

    /// Whether files have somewhere to go. Asked before they are taken.
    pub fn takes_files(&self) -> bool {
        false
    }

    /// Files that were dragged out of the panel have landed, or not.
    pub fn dragged_out(&mut self, _: DragEnd, _: &mut With<'_>) {}
}

impl Part for Tray {}

impl Lends for Tray {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}
