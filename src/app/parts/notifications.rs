//! The notifications of other apps. The app behind it is
//! [`NotificationsApp`](crate::app::notifications::NotificationsApp).
//!
//! Not connected: it starts nothing yet.

use crate::appicons::system::MakeFetch;
use crate::notifications::inbox::Inbox;
use crate::opener::Opener;
use crate::pages::Effect;
use std::sync::Arc;

use super::{Lends, Nothing, Part, Start, With};

pub struct Tools {
    pub inbox: Box<dyn Inbox>,
    pub opener: Arc<dyn Opener>,
    pub icons: Arc<MakeFetch>,
}

pub struct Notifications;

impl Notifications {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    /// What only the notifications page asks for.
    pub fn carry_out(&mut self, _: &Effect, _: &mut With<'_>) {}
}

impl Part for Notifications {}

impl Lends for Notifications {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}
