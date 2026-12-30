//! What the keys and the clicks ask for.

use super::model::{ClipEffect, ClipModel};
use super::{Clipboard, DELETE, OFFER, PIN, SEARCH, item_at, offer};
use crate::clipboard::item::Item;
use crate::clipboard::search::Results;
use crate::pages::context::Context;
use crate::pages::effect::Reply;
use crate::ui::{Id, Key, Stroke};

impl Clipboard {
    /// The user used a row or one of the buttons beside the list.
    pub(super) fn activate(
        &mut self,
        id: Id,
        clip: &ClipModel<'_>,
        cx: &Context<'_>,
        reply: &mut Reply<'_>,
    ) {
        if let Some(item) = item_at(clip, id) {
            return Self::paste(item, reply.shift(), reply);
        }
        let results = self.results(clip);
        let Some(item) = self.current(&results) else {
            return;
        };
        match id {
            DELETE => self.delete(&results, reply),
            PIN => {
                let (id, pinned) = (item.id(), !item.is_pinned());
                // It moves in the list, and stays the chosen one.
                self.chosen = Some(id);
                self.moved_by_keys = true;
                reply.ask(offer::wish(ClipEffect::Pin { id, pinned }));
            }
            OFFER => {
                let Some(offer) = offer::of(item, cx) else {
                    return;
                };
                if offer::adds(&offer) {
                    if self.added == Some(item.id()) {
                        return;
                    }
                    self.added = Some(item.id());
                    self.chosen = Some(item.id());
                }
                reply.ask(offer.effect);
            }
            _ => {}
        }
    }

    fn paste(item: &Item, plain: bool, reply: &mut Reply<'_>) {
        let id = item.id();
        reply.ask(offer::wish(ClipEffect::Paste { id, plain }));
    }

    /// Enter, the arrows, the number keys, Delete and Escape. What is left
    /// is for the text of the search.
    pub(super) fn key(
        &mut self,
        stroke: Stroke,
        clip: &ClipModel<'_>,
        cx: &Context<'_>,
        reply: &mut Reply<'_>,
    ) -> bool {
        let results = self.results(clip);
        let typing = reply.kit.interaction().focused() == Some(SEARCH);
        match stroke.key {
            Key::Enter => {
                if let Some(item) = self.current(&results) {
                    Self::paste(item, stroke.shift, reply);
                }
                true
            }
            Key::Up | Key::Down => {
                self.walk(stroke.key == Key::Down, &results);
                true
            }
            Key::Digit(number) if self.search.is_empty() && !stroke.ctrl => {
                self.swallow = true;
                if let Some(item) = results.slot(usize::from(number)) {
                    Self::paste(item, stroke.shift, reply);
                }
                true
            }
            Key::Delete if !stroke.shift && (!typing || self.search.is_empty()) => {
                self.delete(&results, reply);
                true
            }
            Key::Escape if !self.search.is_empty() => {
                self.search.set_text("");
                self.rewind(cx);
                true
            }
            _ if typing => self.edit(stroke, cx, reply),
            _ => false,
        }
    }

    fn edit(&mut self, stroke: Stroke, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let before = self.search.revision();
        let used = reply.type_key(SEARCH, &mut self.search, stroke);
        if self.search.revision() != before {
            self.rewind(cx);
        }
        used
    }

    /// Another search: back to the top, and the first result is the one.
    pub(super) fn rewind(&mut self, cx: &Context<'_>) {
        self.chosen = None;
        self.moved_by_keys = true;
        let (now, pace) = (cx.env.now, cx.env.pace);
        self.scroll.reveal(0.0, 0.0, now, pace);
    }

    fn walk(&mut self, down: bool, results: &Results<'_>) {
        let hits = results.hits();
        let Some(current) = self.current(results) else {
            return;
        };
        let at = hits.iter().position(|hit| hit.item.id() == current.id());
        let at = at.unwrap_or(0);
        let to = if down {
            (at + 1).min(hits.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.chosen = Some(hits[to].item.id());
        self.reveal = true;
        self.moved_by_keys = true;
    }

    /// Asks for the chosen item to go. The one after it takes its place,
    /// so the key can be pressed again.
    fn delete(&mut self, results: &Results<'_>, reply: &mut Reply<'_>) {
        let Some(current) = self.current(results) else {
            return;
        };
        let hits = results.hits();
        let at = hits.iter().position(|hit| hit.item.id() == current.id());
        let next = at.and_then(|at| {
            let after = hits.get(at + 1);
            after.or_else(|| at.checked_sub(1).and_then(|before| hits.get(before)))
        });
        self.chosen = next.map(|hit| hit.item.id());
        self.moved_by_keys = true;
        reply.ask(offer::wish(ClipEffect::Delete(current.id())));
    }
}
