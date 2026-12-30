//! Keys and the pointer in a text field: what each asks of the editor.
//!
//! The editor knows what a key does to a text. It does not know where the
//! text stands on screen, so everything that depends on that is done
//! here: which place a click means, and where "one line up" is in text
//! that wraps and whose letters differ in width.

use super::Memory;
use super::memory::Goal;
use crate::edit::{Editor, Mode, Motion, cluster, lines};
use crate::geometry::Point;
use crate::render::Result;
use crate::render::text::{Layout, Typesetter};
use crate::ui::interaction::{Key, Phase, Pointed};

/// Further left or right than any line of text runs.
const FAR: f32 = 1.0e6;

/// A key, with what is held down with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stroke {
    pub key: Key,
    pub shift: bool,
    pub ctrl: bool,
}

impl Stroke {
    pub const fn new(key: Key) -> Self {
        Self {
            key,
            shift: false,
            ctrl: false,
        }
    }

    pub const fn shift(self) -> Self {
        Self {
            shift: true,
            ..self
        }
    }

    pub const fn ctrl(self) -> Self {
        Self { ctrl: true, ..self }
    }
}

/// What a key did in a text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    /// The key is not for the text: an arrow up or Enter in a field of
    /// one line, a letter without Ctrl. The page may give it a meaning.
    Unused,
    /// The key was for the text, also when nothing could change, as with
    /// Backspace at the start.
    Used,
    /// Ctrl+C with something selected. The page puts what
    /// [`Editor::copy`] gives on the clipboard.
    Copy,
    /// Ctrl+X with something selected. The page puts what
    /// [`Editor::cut`] takes out on the clipboard.
    Cut,
    /// Ctrl+V. The page hands what is on the clipboard to
    /// [`Editor::paste`].
    Paste,
}

/// What a key asks of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    Leave,
    /// A movement the editor knows by itself.
    Move(Motion),
    /// One line up or down, as the lines stand in the field.
    Line {
        down: bool,
    },
    /// To the start or the end of the line as the field shows it.
    Edge {
        end: bool,
    },
    Backspace,
    Delete,
    DeleteTo(Motion),
    Break,
    SelectAll,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
}

fn plan(stroke: Stroke, mode: Mode) -> Plan {
    let Stroke { key, shift, ctrl } = stroke;
    let several = mode == Mode::MultiLine;
    match (key, ctrl) {
        (Key::Left, false) => Plan::Move(Motion::Left),
        (Key::Left, true) => Plan::Move(Motion::WordLeft),
        (Key::Right, false) => Plan::Move(Motion::Right),
        (Key::Right, true) => Plan::Move(Motion::WordRight),
        // In a field of one line these are for the page: the results
        // under a search field, the button that Enter stands for.
        (Key::Up | Key::Down, false) if several => Plan::Line {
            down: key == Key::Down,
        },
        (Key::Enter, false) if several => Plan::Break,
        (Key::Home, true) => Plan::Move(Motion::TextStart),
        (Key::End, true) => Plan::Move(Motion::TextEnd),
        (Key::Home | Key::End, false) if several => Plan::Edge {
            end: key == Key::End,
        },
        (Key::Home, false) => Plan::Move(Motion::LineStart),
        (Key::End, false) => Plan::Move(Motion::LineEnd),
        (Key::Backspace, false) => Plan::Backspace,
        (Key::Backspace, true) => Plan::DeleteTo(Motion::WordLeft),
        (Key::Delete, false) if shift => Plan::Cut,
        (Key::Delete, false) => Plan::Delete,
        (Key::Delete, true) => Plan::DeleteTo(Motion::WordRight),
        (Key::A, true) => Plan::SelectAll,
        (Key::C, true) => Plan::Copy,
        (Key::X, true) => Plan::Cut,
        (Key::V, true) => Plan::Paste,
        (Key::Z, true) if shift => Plan::Redo,
        (Key::Z, true) => Plan::Undo,
        (Key::Y, true) => Plan::Redo,
        _ => Plan::Leave,
    }
}

/// Hands a key to the editor of a field. `memory` is what the kit kept
/// of the field when it was drawn; without it, lines are the ones the
/// text has by itself.
pub(in crate::ui) fn key(
    memory: Option<&mut Memory>,
    text: &Typesetter,
    editor: &mut Editor,
    stroke: Stroke,
) -> Typed {
    let extend = stroke.shift;
    match plan(stroke, editor.mode()) {
        Plan::Leave => return Typed::Unused,
        Plan::Copy | Plan::Cut if !editor.has_selection() => {}
        Plan::Copy => return Typed::Copy,
        Plan::Cut => return Typed::Cut,
        Plan::Paste => return Typed::Paste,
        Plan::Move(motion) => editor.move_caret(motion, extend),
        Plan::Line { down } => {
            let fallback = if down { Motion::Down } else { Motion::Up };
            let seen = memory.and_then(|memory| line(memory, text, editor, down, extend).ok());
            if seen.is_none() {
                editor.move_caret(fallback, extend);
            }
        }
        Plan::Edge { end } => {
            let fallback = if end {
                Motion::LineEnd
            } else {
                Motion::LineStart
            };
            let seen = memory.and_then(|memory| edge(memory, text, editor, end, extend).ok());
            if seen.is_none() {
                editor.move_caret(fallback, extend);
            }
        }
        // Whether anything changed is the editor's to say: the page reads
        // it from the revision of the text.
        Plan::Backspace => {
            editor.backspace();
        }
        Plan::Delete => {
            editor.delete();
        }
        Plan::DeleteTo(motion) => {
            editor.delete_to(motion);
        }
        Plan::Break => {
            editor.break_line();
        }
        Plan::SelectAll => editor.select_all(),
        Plan::Undo => {
            editor.undo();
        }
        Plan::Redo => {
            editor.redo();
        }
    }
    Typed::Used
}

/// The line of `layout` that a caret at `index` stands on, from zero.
fn line_of(layout: &Layout, index: usize) -> Result<usize> {
    let top = layout.caret(index)?.top();
    Ok((top / layout.line_height()).round().max(0.0) as usize)
}

/// The place on line `line` of `layout` nearest to `x`.
fn on_line(layout: &Layout, text: &str, line: usize, x: f32) -> Result<usize> {
    let middle = (line as f32 + 0.5) * layout.line_height();
    let index = layout.index_at(Point::new(x, middle))?;
    // Past the end of a line, the nearest place lies behind the blank or
    // the line break the line ends in, and that is where the next line
    // starts. One character back is the end of this one.
    if line_of(layout, index)? > line {
        return Ok(cluster::prev(text, index));
    }
    Ok(index)
}

/// Moves the caret one line up or down as the field shows its lines,
/// aiming for the column it started from.
fn line(
    memory: &mut Memory,
    text: &Typesetter,
    editor: &mut Editor,
    down: bool,
    extend: bool,
) -> Result<()> {
    let layout = memory.layout(text, editor.text())?;
    let caret = layout.caret(editor.caret())?;
    let from = line_of(&layout, editor.caret())?;
    let kept = memory
        .goal
        .filter(|goal| goal.caret == editor.caret() && goal.revision == editor.revision());
    let x = kept.map_or(caret.left(), |goal| goal.x);
    match (down, from) {
        (false, 0) => editor.move_caret(Motion::TextStart, extend),
        (true, last) if last + 1 >= layout.lines() => editor.move_caret(Motion::TextEnd, extend),
        _ => {
            let to = if down { from + 1 } else { from - 1 };
            let index = on_line(&layout, editor.text(), to, x)?;
            editor.set_caret(index, extend);
        }
    }
    memory.goal = Some(Goal {
        x,
        caret: editor.caret(),
        revision: editor.revision(),
    });
    Ok(())
}

/// Moves the caret to the start or the end of the line it stands on, as
/// the field shows its lines.
fn edge(
    memory: &mut Memory,
    text: &Typesetter,
    editor: &mut Editor,
    end: bool,
    extend: bool,
) -> Result<()> {
    let layout = memory.layout(text, editor.text())?;
    let from = line_of(&layout, editor.caret())?;
    let x = if end { FAR } else { -FAR };
    let index = on_line(&layout, editor.text(), from, x)?;
    editor.set_caret(index, extend);
    Ok(())
}

/// Hands what the pointer did on a field to its editor. `shift` is
/// whether Shift is held, which stretches the selection to the click.
pub(in crate::ui) fn point(
    memory: &Memory,
    text: &Typesetter,
    editor: &mut Editor,
    pointed: Pointed,
    shift: bool,
) {
    if let Some(index) = memory.index_at(text, editor.text(), pointed.at) {
        press(editor, index, pointed.phase, pointed.clicks, shift);
    }
}

/// What a press at the place `index` of the text selects: one click puts
/// the caret there, a second one takes the word, a third the line, and
/// dragging stretches the selection.
fn press(editor: &mut Editor, index: usize, phase: Phase, clicks: u8, shift: bool) {
    match (phase, clicks) {
        (Phase::Up, _) => {}
        (Phase::Drag, _) => editor.set_caret(index, true),
        (Phase::Down, 0 | 1) => editor.set_caret(index, shift),
        (Phase::Down, 2) => editor.select_word_at(index),
        (Phase::Down, _) => {
            let line = lines::containing(editor.text(), index);
            editor.set_caret(line.start, false);
            editor.set_caret(line.end, true);
        }
    }
}

#[cfg(test)]
mod tests;
