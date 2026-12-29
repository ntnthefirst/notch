//! What undo and redo remember.
//!
//! Every change of the text is one step: what was removed, what came in its
//! place, and the selection before and after. Typing grows the last step
//! instead of adding one, so undo takes back a word at a time and not a
//! letter: a step of typing ends where a new word begins, where the caret
//! is moved, and at every other kind of change. A run of Backspace or of
//! Delete is one step in the same way.
//!
//! The steps are limited in number and in size, oldest first out. The
//! newest step always stays, so the last change can always be taken back.

use std::fmt;

use crate::theme::edit::{UNDO_MAX_BYTES, UNDO_MAX_STEPS};

/// The two ends of a selection. They are equal when nothing is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub anchor: usize,
    pub caret: usize,
}

impl Selection {
    pub(super) const fn collapsed(at: usize) -> Self {
        Self {
            anchor: at,
            caret: at,
        }
    }
}

/// How a step came about, which decides whether the next one joins it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Typing,
    Backspace,
    Delete,
    /// Pasting, cutting, a line break and everything else: always a step
    /// of its own.
    Single,
}

pub(super) struct Step {
    /// Where the change starts.
    pub at: usize,
    pub removed: String,
    pub inserted: String,
    pub before: Selection,
    pub after: Selection,
    pub kind: Kind,
}

impl Step {
    fn size(&self) -> usize {
        self.removed.len() + self.inserted.len()
    }

    /// Takes `next` into this step when the two are one run of typing or
    /// deleting. Hands `next` back when they are not.
    fn absorb(&mut self, next: Step) -> Option<Step> {
        let joins = match (self.kind, next.kind) {
            (Kind::Typing, Kind::Typing) => {
                next.removed.is_empty()
                    && next.at == self.at + self.inserted.len()
                    && !starts_new_word(&self.inserted, &next.inserted)
            }
            (Kind::Backspace, Kind::Backspace) => next.at + next.removed.len() == self.at,
            (Kind::Delete, Kind::Delete) => next.at == self.at,
            _ => false,
        };
        if !joins {
            return Some(next);
        }
        match next.kind {
            Kind::Backspace => {
                self.removed.insert_str(0, &next.removed);
                self.at = next.at;
            }
            Kind::Delete => self.removed.push_str(&next.removed),
            _ => self.inserted.push_str(&next.inserted),
        }
        self.after = next.after;
        None
    }
}

impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // What was typed is as private as the text itself.
        write!(
            f,
            "Step({:?} at {}, {} bytes out, {} bytes in)",
            self.kind,
            self.at,
            self.removed.len(),
            self.inserted.len()
        )
    }
}

/// Whether `typed` begins a word after `earlier` ended one.
fn starts_new_word(earlier: &str, typed: &str) -> bool {
    let ended = earlier.chars().next_back().is_some_and(char::is_whitespace);
    let begins = typed.chars().next().is_some_and(|c| !c.is_whitespace());
    ended && begins
}

#[derive(Debug, Default)]
pub(super) struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
    /// Whether the newest step may still grow.
    open: bool,
    /// The size of all steps in both lists together.
    bytes: usize,
}

impl History {
    pub(super) fn record(&mut self, step: Step) {
        // A new change makes what was undone impossible to bring back.
        self.bytes -= self.undone.iter().map(Step::size).sum::<usize>();
        self.undone.clear();
        let size = step.size();
        let open = self.open && step.kind != Kind::Single;
        let left = match self.done.last_mut().filter(|_| open) {
            Some(last) => last.absorb(step),
            None => Some(step),
        };
        self.open = left.as_ref().is_none_or(|step| step.kind != Kind::Single);
        self.done.extend(left);
        self.bytes += size;
        self.trim();
    }

    /// Ends the run of typing or deleting: the next change is a new step.
    pub(super) fn seal(&mut self) {
        self.open = false;
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub(super) fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Takes the newest step back out of `text` and gives the selection
    /// from before it.
    pub(super) fn undo(&mut self, text: &mut String) -> Option<Selection> {
        let step = self.done.pop()?;
        self.open = false;
        text.replace_range(step.at..step.at + step.inserted.len(), &step.removed);
        let selection = step.before;
        self.undone.push(step);
        Some(selection)
    }

    /// Puts the step that was undone last back into `text` and gives the
    /// selection from after it.
    pub(super) fn redo(&mut self, text: &mut String) -> Option<Selection> {
        let step = self.undone.pop()?;
        self.open = false;
        text.replace_range(step.at..step.at + step.removed.len(), &step.inserted);
        let selection = step.after;
        self.done.push(step);
        Some(selection)
    }

    /// Lets the oldest steps go until the limits hold again.
    fn trim(&mut self) {
        let mut drop = 0;
        let mut bytes = self.bytes;
        while self.done.len() - drop > 1
            && (self.done.len() - drop > UNDO_MAX_STEPS || bytes > UNDO_MAX_BYTES)
        {
            bytes -= self.done[drop].size();
            drop += 1;
        }
        self.done.drain(..drop);
        self.bytes = bytes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(at: usize, text: &str) -> Step {
        Step {
            at,
            removed: String::new(),
            inserted: text.to_owned(),
            before: Selection::collapsed(at),
            after: Selection::collapsed(at + text.len()),
            kind: Kind::Typing,
        }
    }

    fn pasted(at: usize, text: &str) -> Step {
        Step {
            kind: Kind::Single,
            ..typed(at, text)
        }
    }

    #[test]
    fn letters_of_one_word_are_one_step() {
        let mut history = History::default();
        for (at, letter) in ["h", "o", "i", " "].into_iter().enumerate() {
            history.record(typed(at, letter));
        }
        assert_eq!(history.done.len(), 1);
        assert_eq!(history.done[0].inserted, "hoi ");
        // The next word is a new step, and so is a letter typed elsewhere.
        history.record(typed(4, "d"));
        history.record(typed(5, "u"));
        history.record(typed(0, "x"));
        let steps: Vec<&str> = history.done.iter().map(|s| s.inserted.as_str()).collect();
        assert_eq!(steps, ["hoi ", "du", "x"]);
    }

    #[test]
    fn a_sealed_run_and_a_single_step_do_not_grow() {
        let mut history = History::default();
        history.record(typed(0, "a"));
        history.seal();
        history.record(typed(1, "b"));
        history.record(pasted(2, "c"));
        history.record(typed(3, "d"));
        history.record(typed(4, "e"));
        let steps: Vec<&str> = history.done.iter().map(|s| s.inserted.as_str()).collect();
        assert_eq!(steps, ["a", "b", "c", "de"]);
    }

    #[test]
    fn undo_and_redo_move_steps_between_the_lists() {
        let mut history = History::default();
        let mut text = String::from("hoi");
        history.record(typed(0, "hoi"));
        assert_eq!(history.undo(&mut text), Some(Selection::collapsed(0)));
        assert_eq!(text, "");
        assert!(history.can_redo() && !history.can_undo());
        assert_eq!(history.redo(&mut text), Some(Selection::collapsed(3)));
        assert_eq!(text, "hoi");
        assert_eq!(history.redo(&mut text), None);
        // A new change after an undo throws the undone step away.
        history.undo(&mut text);
        history.record(pasted(0, "dag"));
        assert!(!history.can_redo());
        assert_eq!(history.bytes, 3);
    }

    #[test]
    fn the_oldest_steps_leave_when_there_are_too_many() {
        let mut history = History::default();
        for at in 0..UNDO_MAX_STEPS + 10 {
            history.record(pasted(at, "x"));
        }
        assert_eq!(history.done.len(), UNDO_MAX_STEPS);
        assert_eq!(history.done[0].at, 10);
        assert_eq!(history.bytes, UNDO_MAX_STEPS);
    }

    #[test]
    fn the_oldest_steps_leave_when_they_take_too_much_room() {
        let mut history = History::default();
        let large = "x".repeat(UNDO_MAX_BYTES / 2);
        history.record(pasted(0, &large));
        history.record(pasted(0, &large));
        assert_eq!(history.done.len(), 2);
        history.record(pasted(0, "y"));
        assert_eq!(history.done.len(), 2);
        assert_eq!(history.done[1].inserted, "y");
        // One step larger than everything allowed still stays.
        let huge = "x".repeat(UNDO_MAX_BYTES + 1);
        history.record(pasted(0, &huge));
        assert_eq!(history.done.len(), 1);
        assert_eq!(history.bytes, UNDO_MAX_BYTES + 1);
    }

    #[test]
    fn a_step_shows_sizes_but_no_text() {
        let shown = format!("{:?}", typed(3, "geheim"));
        assert!(!shown.contains("geheim"));
        assert!(shown.contains("6 bytes in"));
    }
}
