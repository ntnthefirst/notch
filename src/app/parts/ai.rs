//! The AI tools: what they do and ask, and their links. The app behind it
//! is [`AiPart`](crate::app::ai::AiPart), on the hub of
//! [`Start::hub`](super::Start::hub).
//!
//! Not connected: it starts nothing yet.

use super::{Lends, Nothing, Part, Start, With};
use crate::ai::link::Roots;
use crate::pages::ai::AiEffect;

pub struct Tools {
    pub roots: Roots,
}

pub struct Ai;

impl Ai {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    pub fn carry_out(&mut self, _: AiEffect, _: &mut With<'_>) {}
}

impl Part for Ai {}

impl Lends for Ai {
    type Lent<'a> = Nothing;

    fn lend(&self) -> Nothing {
        Nothing
    }
}
