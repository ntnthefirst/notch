//! Digits that roll when a number changes.
//!
//! The old and the new text are lined up from the right, as numbers are, so
//! the units stay under the units. Each cell whose character changes rolls:
//! the old character leaves and the new one arrives from the other side.
//! All cells roll the same way, up when the number grew and down when it
//! shrank, and the cells further left start a little later.

use std::cmp::Ordering;

use crate::theme::motion as tokens;

/// Which way the characters travel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollDirection {
    /// The old character leaves at the top, the new one comes from below.
    Up,
    /// The old character leaves at the bottom, the new one comes from above.
    Down,
}

/// One character position, before and after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The character that was here; `None` when the text was shorter.
    pub from: Option<char>,
    /// The character that will be here; `None` when the text gets shorter.
    pub to: Option<char>,
}

impl Cell {
    /// Whether this cell rolls. A cell that keeps its character stands still.
    pub fn moves(&self) -> bool {
        self.from != self.to
    }
}

/// Where the two characters of a rolling cell are, in line heights from the
/// resting place. Negative is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offsets {
    /// The character that leaves; 0 at the start.
    pub outgoing: f32,
    /// The character that arrives; 0 at the end.
    pub incoming: f32,
}

/// The change from one text to another, cell by cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roll {
    /// From left to right, as drawn.
    cells: Vec<Cell>,
    direction: RollDirection,
}

impl Roll {
    /// The roll from `from` to `to`. It goes up when the digits of `to` make
    /// the larger number and down when they make the smaller one; a leading
    /// minus sign is understood. Where that is not what is meant, as when a
    /// clock passes midnight, use [`Roll::toward`].
    pub fn between(from: &str, to: &str) -> Self {
        let direction = match value_order(from, to) {
            Ordering::Greater => RollDirection::Down,
            Ordering::Less | Ordering::Equal => RollDirection::Up,
        };
        Self::toward(from, to, direction)
    }

    /// The roll from `from` to `to` in a given direction.
    pub fn toward(from: &str, to: &str, direction: RollDirection) -> Self {
        let mut old = from.chars().rev();
        let mut new = to.chars().rev();
        let mut cells = Vec::new();
        loop {
            let cell = Cell {
                from: old.next(),
                to: new.next(),
            };
            if cell.from.is_none() && cell.to.is_none() {
                break;
            }
            cells.push(cell);
        }
        cells.reverse();
        Self { cells, direction }
    }

    pub fn direction(&self) -> RollDirection {
        self.direction
    }

    /// The cells from left to right.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Whether nothing changes at all.
    pub fn is_still(&self) -> bool {
        !self.cells.iter().any(Cell::moves)
    }

    /// How far the cell at `index` has rolled, from 0 to 1, when the whole
    /// roll is at `progress`. Cells further left start later; all of them
    /// are done when the roll is. A cell that does not move is always done.
    pub fn cell_progress(&self, index: usize, progress: f32) -> f32 {
        let moves = self.cells.get(index).is_some_and(Cell::moves);
        if !moves || progress.is_nan() {
            return 1.0;
        }
        let moving = |cells: &[Cell]| cells.iter().filter(|cell| cell.moves()).count() as f32;
        // Cells to the right of this one start before it.
        let earlier = moving(self.cells.get(index + 1..).unwrap_or_default());
        let others = moving(&self.cells) - 1.0;
        let lag = if others > 0.0 {
            tokens::ROLL_STAGGER.min(tokens::ROLL_STAGGER_LIMIT / others)
        } else {
            0.0
        };
        let own_share = 1.0 - lag * others;
        ((progress - lag * earlier) / own_share).clamp(0.0, 1.0)
    }

    /// Where to draw the two characters of the cell at `index`.
    pub fn offsets(&self, index: usize, progress: f32) -> Offsets {
        let rolled = self.cell_progress(index, progress);
        let way = match self.direction {
            RollDirection::Up => -1.0,
            RollDirection::Down => 1.0,
        };
        Offsets {
            outgoing: way * rolled,
            incoming: way * (rolled - 1.0),
        }
    }
}

/// How the number in `from` compares to the number in `to`, going by their
/// digits and a leading minus sign. Separators and units are ignored.
fn value_order(from: &str, to: &str) -> Ordering {
    let (old_negative, old) = digits(from);
    let (new_negative, new) = digits(to);
    let by_size = old.len().cmp(&new.len()).then_with(|| old.cmp(&new));
    match (old_negative, new_negative) {
        (false, false) => by_size,
        (true, true) => by_size.reverse(),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
    }
}

/// Whether `text` is a negative number, and its digits without leading
/// zeros. Minus zero is not negative.
fn digits(text: &str) -> (bool, Vec<u32>) {
    let all: Vec<u32> = text.chars().filter_map(|c| c.to_digit(10)).collect();
    let leading_zeros = all.iter().take_while(|&&digit| digit == 0).count();
    let significant = all[leading_zeros..].to_vec();
    let minus = text.trim_start().starts_with(['-', '\u{2212}']);
    (minus && !significant.is_empty(), significant)
}

#[cfg(test)]
mod tests;
