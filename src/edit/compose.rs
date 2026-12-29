//! Text an input method is still composing.
//!
//! An input method, as used for Chinese, Japanese and Korean, shows what
//! is being typed in the field before the user settles on it. That text is
//! part of the field for the renderer, which underlines it, but not yet a
//! change: undo knows nothing of it until it is committed, and cancelling
//! brings back exactly what was there, including a selection the
//! composition had replaced.
//!
//! The input method keeps the keyboard to itself while it composes. Should
//! any other action reach the field anyway, a click for instance, the
//! composition is first committed as it stands.

use std::ops::Range;

use super::history::{Kind, Selection, Step};
use super::{Editor, clean, cluster};

pub(super) struct Composition {
    start: usize,
    len: usize,
    /// What was selected when the composition began, and gave way to it.
    replaced: String,
    /// The selection from before the composition began.
    before: Selection,
}

impl Composition {
    pub(super) fn range(&self) -> Range<usize> {
        self.start..self.start + self.len
    }
}

impl Editor {
    /// Shows `text` as the composition: starts one at the caret, in place
    /// of the selection, or replaces the one that is going on. `caret` is
    /// where the input method has its caret, as a byte offset into `text`;
    /// without one it stands behind the text.
    pub fn set_composition(&mut self, text: &str, caret: Option<usize>) {
        self.history.seal();
        self.goal_column = None;
        let mut composition = self.composition.take().unwrap_or_else(|| {
            let range = self.selection();
            let before = self.selected();
            let replaced = self.text[range.clone()].to_owned();
            self.text.replace_range(range.clone(), "");
            Composition {
                start: range.start,
                len: 0,
                replaced,
                before,
            }
        });
        let shown = clean::insertable(text, self.mode, self.room(composition.len));
        self.text.replace_range(composition.range(), &shown);
        composition.len = shown.len();
        self.revision += 1;
        let inside = cluster::floor(&shown, caret.unwrap_or(shown.len()));
        let caret = cluster::ceil(&self.text, composition.start + inside);
        self.select(Selection::collapsed(caret));
        self.composition = Some(composition);
    }

    /// Ends the composition and keeps its text: `text` when the input
    /// method names the result, or what is shown when it does not. Undo
    /// takes the result back in one step. Without a composition, `text` is
    /// simply typed. Returns whether anything was committed or typed.
    pub fn commit_composition(&mut self, text: Option<&str>) -> bool {
        let Some(composition) = self.composition.take() else {
            return text.is_some_and(|text| self.insert(text));
        };
        let range = composition.range();
        let kept = match text {
            Some(text) => {
                let kept = clean::insertable(text, self.mode, self.room(range.len()));
                self.text.replace_range(range.clone(), &kept);
                self.revision += 1;
                kept
            }
            None => self.text[range.clone()].to_owned(),
        };
        let caret = cluster::ceil(&self.text, range.start + kept.len());
        let after = Selection::collapsed(caret);
        self.select(after);
        if !(kept.is_empty() && composition.replaced.is_empty()) {
            self.history.record(Step {
                at: range.start,
                removed: composition.replaced,
                inserted: kept,
                before: composition.before,
                after,
                kind: Kind::Single,
            });
        }
        true
    }

    /// Ends the composition and drops its text. The field is again as it
    /// was before the composition began. Returns whether there was one.
    pub fn cancel_composition(&mut self) -> bool {
        let Some(composition) = self.composition.take() else {
            return false;
        };
        self.text
            .replace_range(composition.range(), &composition.replaced);
        self.revision += 1;
        self.select(composition.before);
        true
    }
}
