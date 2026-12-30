//! What the panel window makes of a gesture by itself, taken to the same
//! place as the gestures the host reads from raw input. The window calls
//! these for the gestures it recognises and hands over the rest as
//! input: a gesture that came in both ways would count twice.

use super::super::context::Context;
use super::super::effect::Effect;
use super::keyboard::By;
use super::{Face, Host};
use crate::panel::{MediaIntent, PageIntent};

impl Host {
    /// The window asks for another page. While the panel is not open,
    /// only a page by its name means something: the panel opens on it.
    pub fn page_intent(&mut self, intent: PageIntent, cx: &Context<'_>) {
        match (intent, self.face) {
            (PageIntent::Show(page), Face::Open) => self.go(page, By::Pointer, cx),
            (PageIntent::Show(page), _) => self.open(Some(page)),
            (PageIntent::Next, Face::Open) => self.step(1, false, By::Pointer, cx),
            (PageIntent::Previous, Face::Open) => self.step(-1, false, By::Pointer, cx),
            (PageIntent::Next | PageIntent::Previous, _) => {}
        }
    }

    /// The window read a gesture for the music on the small notch.
    pub fn media_intent(&mut self, intent: MediaIntent, cx: &Context<'_>) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.small.intent(intent, cx, &mut effects);
        effects
    }
}
