//! Moving the caret with the keyboard.
//!
//! Up and Down move between the lines the text itself has and aim for the
//! same column, counted in characters. A renderer that wraps lines or uses
//! a proportional font knows better where "straight up" is: it finds that
//! place itself and calls [`Editor::set_caret`].

use super::{Editor, cluster, lines, word};

/// A way the keyboard moves the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// One character back, never into the middle of one.
    Left,
    /// One character forward.
    Right,
    /// To the start of the word before the caret (Ctrl+Left).
    WordLeft,
    /// To the start of the next word (Ctrl+Right).
    WordRight,
    /// One line up, to the same column. On the first line: to its start.
    Up,
    /// One line down. On the last line: to its end.
    Down,
    /// Home.
    LineStart,
    /// End: before the line break.
    LineEnd,
    /// Ctrl+Home.
    TextStart,
    /// Ctrl+End.
    TextEnd,
}

impl Editor {
    /// Moves the caret. With `extend`, as with Shift held, the selection
    /// stretches from where it began to the new place; without, it is let
    /// go of.
    pub fn move_caret(&mut self, motion: Motion, extend: bool) {
        self.commit_composition(None);
        self.history.seal();
        let lets_go = !extend && self.has_selection();
        let to = match motion {
            // An arrow first lets go of a selection, at the side it points
            // to, and only moves on at the next press.
            Motion::Left if lets_go => self.selection().start,
            Motion::Right if lets_go => self.selection().end,
            _ => self.target(motion),
        };
        if !matches!(motion, Motion::Up | Motion::Down) {
            self.goal_column = None;
        }
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
    }

    /// Where `motion` takes the caret from where it stands.
    pub(super) fn target(&mut self, motion: Motion) -> usize {
        let (text, caret) = (self.text.as_str(), self.caret);
        match motion {
            Motion::Left => cluster::prev(text, caret),
            Motion::Right => cluster::next(text, caret),
            Motion::WordLeft => word::prev_start(text, caret),
            Motion::WordRight => word::next_start(text, caret),
            Motion::LineStart => lines::start(text, caret),
            Motion::LineEnd => lines::end(text, caret),
            Motion::TextStart => 0,
            Motion::TextEnd => text.len(),
            Motion::Up => self.vertical(false),
            Motion::Down => self.vertical(true),
        }
    }

    fn vertical(&mut self, down: bool) -> usize {
        let (text, caret) = (self.text.as_str(), self.caret);
        let start = lines::start(text, caret);
        let column = *self
            .goal_column
            .get_or_insert_with(|| lines::column(text, start, caret));
        let line = if down {
            lines::below(text, lines::end(text, caret))
        } else {
            lines::above(text, start)
        };
        match line {
            Some(line) => lines::at_column(text, line, column),
            None if down => text.len(),
            None => 0,
        }
    }
}
