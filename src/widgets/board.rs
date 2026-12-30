//! The widgets as they stand: each with its data, its ticks and what is
//! wrong with it. The app fills a board from the folder and the sources;
//! the widgets page draws it.

use std::fmt;

use super::local::checklist::Ticks;
use super::model::{Widget, WidgetId};
use crate::json::Value;

/// One widget that can be shown.
#[derive(Clone, PartialEq)]
pub struct Card {
    pub widget: Widget,
    /// What its source gave last, once it has.
    pub data: Option<Value>,
    pub ticks: Ticks,
    /// Why what is shown may be old: the file or the source is in trouble.
    pub trouble: Option<String>,
    /// When `data`, or the widget itself, was last as it should be, on
    /// the clock of the app.
    pub good_ms: Option<u64>,
}

impl Card {
    pub fn new(widget: Widget) -> Self {
        Self {
            widget,
            data: None,
            ticks: Ticks::default(),
            trouble: None,
            good_ms: None,
        }
    }

    /// Whether the card waits for the first answer of a server.
    pub fn is_waiting(&self) -> bool {
        let network = self.widget.source.as_ref().is_some_and(|s| s.is_network());
        network && self.data.is_none() && self.trouble.is_none()
    }
}

/// Leaves the content out: a widget can hold anything the user wrote.
impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Card").finish_non_exhaustive()
    }
}

/// A file in the widgets folder that is not a widget.
#[derive(Clone, PartialEq, Eq)]
pub struct Broken {
    pub file: String,
    /// What is wrong with it, without the name of the file.
    pub sentence: String,
}

impl fmt::Debug for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Broken").finish_non_exhaustive()
    }
}

/// Everything the widgets page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    /// In the order they are shown.
    pub cards: Vec<Card>,
    pub broken: Vec<Broken>,
    /// Why the last thing the user asked for did not happen.
    pub problem: Option<String>,
}

impl Board {
    pub fn card(&self, id: &WidgetId) -> Option<&Card> {
        self.cards.iter().find(|card| &card.widget.id == id)
    }

    /// Whether the folder has a file for the widget `id`, good or not.
    pub fn has(&self, id: &str) -> bool {
        self.cards.iter().any(|card| card.widget.id.as_str() == id)
            || self
                .broken
                .iter()
                .any(|broken| broken.file.strip_suffix(".json") == Some(id))
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.broken.is_empty()
    }
}
