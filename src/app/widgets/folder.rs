//! The board from the folder: what is new is read, and what a widget had
//! stays with it.

use super::WidgetSources;
use crate::widgets::board::{Broken, Card};
use crate::widgets::local::checklist;
use crate::widgets::model::{Source, WidgetId};
use crate::widgets::store::{self, Skipped};

impl WidgetSources {
    /// Reads the folder again.
    pub fn reload(&mut self, now_ms: u64) {
        let listing = store::list(&self.dir, self.lang);
        let mut before = std::mem::take(&mut self.board.cards);
        // What a bad file made a card say goes once the file is good.
        let stale = std::mem::take(&mut self.stale);
        let mut cards = Vec::new();
        for widget in listing.widgets {
            let old = take(&mut before, &widget.id);
            let same = old
                .as_ref()
                .is_some_and(|old| old.widget.source == widget.source);
            let mut card = Card::new(widget);
            if let Some(old) = old.filter(|_| same) {
                card.data = old.data;
                card.good_ms = old.good_ms;
                card.trouble = old.trouble.filter(|_| !stale.contains(&card.widget.id));
            } else {
                self.due.remove(&card.widget.id);
                card.good_ms = Some(now_ms);
            }
            if matches!(card.widget.source, Some(Source::Checklist)) {
                card.ticks = checklist::load(&self.dir, &card.widget);
                card.data = Some(checklist::data(&card.widget, &card.ticks));
            }
            cards.push(card);
        }
        let mut broken = Vec::new();
        for skipped in listing.skipped {
            let sentence = reason(&skipped, self.lang);
            let id = skipped.file.strip_suffix(".json").and_then(WidgetId::parse);
            match id.and_then(|id| take(&mut before, &id)) {
                // It was good until now: keep showing it, and say why it
                // no longer changes.
                Some(mut old) => {
                    old.trouble = Some(sentence);
                    self.stale.insert(old.widget.id.clone());
                    cards.push(old);
                }
                None => broken.push(Broken {
                    file: skipped.file,
                    sentence,
                }),
            }
        }
        cards.sort_by(|one, two| one.widget.id.cmp(&two.widget.id));
        self.any = !cards.is_empty() || !broken.is_empty();
        self.board.cards = cards;
        self.board.broken = broken;
        self.board.problem = None;
        self.loaded = true;
    }
}

fn take(cards: &mut Vec<Card>, id: &WidgetId) -> Option<Card> {
    let index = cards.iter().position(|card| &card.widget.id == id)?;
    Some(cards.swap_remove(index))
}

/// What is wrong with a file, without the name the card already shows.
fn reason(skipped: &Skipped, lang: crate::strings::Lang) -> String {
    let sentence = skipped.sentence(lang);
    let named = format!("{}: ", skipped.file);
    sentence
        .strip_prefix(&named)
        .map_or_else(|| sentence.clone(), str::to_owned)
}
