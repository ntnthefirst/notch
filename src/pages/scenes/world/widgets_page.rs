//! The cards of the widgets, for the widgets page.

use super::{World, known};
use crate::dev::sample::{State, widgets};
use crate::strings::Lang;
use crate::theme::clock::MINUTE_MS;
use crate::widgets::board::{Board, Broken, Card};

impl World {
    /// The widgets that ship with the app, and in a busy state two of the
    /// user's own. A failing source keeps what it had two hours ago.
    #[must_use]
    pub fn with_widgets(mut self, state: State) -> Self {
        let now = self.now_ms();
        self.widgets = Some(board(state, self.lang, now));
        self
    }
}

/// How long ago a source that fails now last answered.
const ANSWERED_MS: u64 = 2 * 60 * MINUTE_MS;

fn board(state: State, lang: Lang, now_ms: u64) -> Board {
    let sample = known(widgets::sample(state, lang));
    let answered = known(widgets::sample(State::Full, lang));
    let mut board = Board::default();
    for (index, card) in sample.cards.into_iter().enumerate() {
        let mut shown = Card {
            data: card.data,
            ticks: card.ticks,
            trouble: card.problem,
            good_ms: Some(now_ms),
            ..Card::new(card.widget)
        };
        // The weather answered before it failed; the stars never have.
        if state == State::Failing && index == 0 {
            shown.data = answered.cards.first().and_then(|card| card.data.clone());
            shown.good_ms = Some(now_ms.saturating_sub(ANSWERED_MS));
        }
        board.cards.push(shown);
    }
    for skipped in sample.skipped {
        let (file, sentence) = skipped.split_once(": ").unwrap_or((&skipped, ""));
        board.broken.push(Broken {
            file: file.to_owned(),
            sentence: sentence.to_owned(),
        });
    }
    board
}
