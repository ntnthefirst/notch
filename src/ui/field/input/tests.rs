use super::*;
use crate::render::text::Fit;

/// Three lines of the text's own: a long one, a short one, a long one.
const VERSE: &str = "een lange regel\nkort\nnog een lange regel";
const FIRST_END: usize = 15;
const SHORT_END: usize = 20;
const LAST_START: usize = 21;

fn stroke(key: Key) -> Stroke {
    Stroke::new(key)
}

fn note(text: &str, caret: usize) -> Editor {
    let mut editor = Editor::with_text(Mode::MultiLine, text);
    editor.set_caret(caret, false);
    editor
}

/// What the kit keeps of a field of several lines that is `width` wide.
fn drawn(width: f32) -> Memory {
    let mut memory = Memory::new(0.0);
    memory.fit = Fit::wrap(width);
    memory
}

/// The line the caret of `editor` stands on in a field `width` wide.
fn caret_line(text: &Typesetter, memory: &Memory, editor: &Editor) -> usize {
    let layout = memory.layout(text, editor.text()).unwrap();
    line_of(&layout, editor.caret()).unwrap()
}

#[test]
fn arrows_move_by_character_and_with_ctrl_by_word() {
    let one = Mode::SingleLine;
    assert_eq!(plan(stroke(Key::Left), one), Plan::Move(Motion::Left));
    assert_eq!(
        plan(stroke(Key::Right).ctrl(), one),
        Plan::Move(Motion::WordRight)
    );
    assert_eq!(
        plan(stroke(Key::Home).ctrl().shift(), one),
        Plan::Move(Motion::TextStart)
    );
    assert_eq!(plan(stroke(Key::End), one), Plan::Move(Motion::LineEnd));
}

#[test]
fn a_field_of_one_line_leaves_up_down_and_enter_to_the_page() {
    for key in [Key::Up, Key::Down, Key::Enter] {
        assert_eq!(plan(stroke(key), Mode::SingleLine), Plan::Leave);
    }
    let several = Mode::MultiLine;
    assert_eq!(plan(stroke(Key::Up), several), Plan::Line { down: false });
    assert_eq!(plan(stroke(Key::Down), several), Plan::Line { down: true });
    assert_eq!(plan(stroke(Key::Enter), several), Plan::Break);
    assert_eq!(plan(stroke(Key::End), several), Plan::Edge { end: true });
    // With Ctrl, Enter is the page's again: done, send.
    assert_eq!(plan(stroke(Key::Enter).ctrl(), several), Plan::Leave);
}

#[test]
fn deleting_takes_a_character_or_with_ctrl_a_word() {
    let one = Mode::SingleLine;
    assert_eq!(plan(stroke(Key::Backspace), one), Plan::Backspace);
    assert_eq!(
        plan(stroke(Key::Backspace).ctrl(), one),
        Plan::DeleteTo(Motion::WordLeft)
    );
    assert_eq!(plan(stroke(Key::Delete), one), Plan::Delete);
    assert_eq!(
        plan(stroke(Key::Delete).ctrl(), one),
        Plan::DeleteTo(Motion::WordRight)
    );
    assert_eq!(plan(stroke(Key::Delete).shift(), one), Plan::Cut);
}

#[test]
fn letters_are_shortcuts_only_with_ctrl() {
    let one = Mode::SingleLine;
    let shortcuts = [
        (Key::A, Plan::SelectAll),
        (Key::C, Plan::Copy),
        (Key::X, Plan::Cut),
        (Key::V, Plan::Paste),
        (Key::Z, Plan::Undo),
        (Key::Y, Plan::Redo),
    ];
    for (key, asked) in shortcuts {
        assert_eq!(plan(stroke(key), one), Plan::Leave, "{key:?}");
        assert_eq!(plan(stroke(key).ctrl(), one), asked, "{key:?}");
    }
    assert_eq!(plan(stroke(Key::Z).ctrl().shift(), one), Plan::Redo);
    // Keys that move through the page are never for the text.
    for key in [Key::Tab, Key::BackTab, Key::Escape, Key::Space] {
        assert_eq!(plan(stroke(key), one), Plan::Leave, "{key:?}");
    }
}

#[test]
fn keys_change_the_editor_and_say_what_is_left_to_do() {
    let text = Typesetter::new().unwrap();
    let mut editor = Editor::with_text(Mode::SingleLine, "melk en brood");
    let send = |editor: &mut Editor, stroke: Stroke| key(None, &text, editor, stroke);
    assert_eq!(send(&mut editor, stroke(Key::Up)), Typed::Unused);
    assert_eq!(send(&mut editor, stroke(Key::Enter)), Typed::Unused);
    // Nothing is selected yet: there is nothing for the clipboard.
    assert_eq!(send(&mut editor, stroke(Key::C).ctrl()), Typed::Used);
    assert_eq!(
        send(&mut editor, stroke(Key::Left).ctrl().shift()),
        Typed::Used
    );
    assert_eq!(editor.selection(), 8..13);
    assert_eq!(send(&mut editor, stroke(Key::C).ctrl()), Typed::Copy);
    assert_eq!(send(&mut editor, stroke(Key::X).ctrl()), Typed::Cut);
    assert_eq!(send(&mut editor, stroke(Key::V).ctrl()), Typed::Paste);
    assert_eq!(editor.text(), "melk en brood");
    assert_eq!(send(&mut editor, stroke(Key::Backspace)), Typed::Used);
    assert_eq!(editor.text(), "melk en ");
    assert_eq!(send(&mut editor, stroke(Key::Z).ctrl()), Typed::Used);
    assert_eq!(editor.text(), "melk en brood");
    assert_eq!(send(&mut editor, stroke(Key::A).ctrl()), Typed::Used);
    assert_eq!(editor.selection(), 0..13);
}

#[test]
fn a_field_that_was_never_drawn_uses_the_lines_of_the_text() {
    let text = Typesetter::new().unwrap();
    let mut editor = note(VERSE, FIRST_END);
    assert_eq!(
        key(None, &text, &mut editor, stroke(Key::Down)),
        Typed::Used
    );
    assert_eq!(editor.caret(), SHORT_END);
    assert_eq!(
        key(None, &text, &mut editor, stroke(Key::Home)),
        Typed::Used
    );
    assert_eq!(editor.caret(), FIRST_END + 1);
}

#[test]
fn up_and_down_keep_their_place_across_a_short_line() {
    let text = Typesetter::new().unwrap();
    let mut memory = drawn(1000.0);
    let mut editor = note(VERSE, FIRST_END);
    let layout = memory.layout(&text, VERSE).unwrap();
    let x = layout.caret(FIRST_END).unwrap().left();
    let below = layout
        .index_at(Point::new(x, 2.5 * layout.line_height()))
        .unwrap();
    let mut send =
        |editor: &mut Editor, pressed: Key| key(Some(&mut memory), &text, editor, stroke(pressed));
    send(&mut editor, Key::Down);
    assert_eq!(editor.caret(), SHORT_END);
    // Not the fourth letter of the last line, but the place under where
    // the caret came from.
    send(&mut editor, Key::Down);
    assert_eq!(editor.caret(), below);
    assert!(editor.caret() > LAST_START + 4);
    send(&mut editor, Key::Up);
    send(&mut editor, Key::Up);
    assert_eq!(editor.caret(), FIRST_END);
    // On the first line there is no line above: to the start.
    send(&mut editor, Key::Up);
    assert_eq!(editor.caret(), 0);
    for _ in 0..3 {
        send(&mut editor, Key::Down);
    }
    assert_eq!(editor.caret(), VERSE.len());
}

#[test]
fn any_other_movement_makes_up_and_down_start_from_the_caret() {
    let text = Typesetter::new().unwrap();
    let mut memory = drawn(1000.0);
    let mut editor = note(VERSE, FIRST_END);
    key(Some(&mut memory), &text, &mut editor, stroke(Key::Down));
    key(Some(&mut memory), &text, &mut editor, stroke(Key::Left));
    key(Some(&mut memory), &text, &mut editor, stroke(Key::Down));
    // From the third letter of "kort", not from the end of the first line.
    assert!(editor.caret() < LAST_START + 6);
}

#[test]
fn shift_stretches_the_selection_over_lines() {
    let text = Typesetter::new().unwrap();
    let mut memory = drawn(1000.0);
    let mut editor = note(VERSE, 4);
    let down = stroke(Key::Down).shift();
    key(Some(&mut memory), &text, &mut editor, down);
    assert_eq!(editor.anchor(), 4);
    assert_eq!(caret_line(&text, &memory, &editor), 1);
    assert_eq!(editor.selection().start, 4);
}

#[test]
fn home_and_end_stay_on_the_line_as_the_field_shows_it() {
    let text = Typesetter::new().unwrap();
    // Narrow enough to wrap this into several lines.
    let mut memory = drawn(90.0);
    let words = "aaa bbb ccc ddd eee fff ggg hhh iii jjj";
    let mut editor = note(words, 1);
    let layout = memory.layout(&text, words).unwrap();
    assert!(layout.lines() >= 3);
    key(Some(&mut memory), &text, &mut editor, stroke(Key::End));
    let end = editor.caret();
    assert_eq!(caret_line(&text, &memory, &editor), 0);
    assert!(end > 1 && end < words.len());
    // The line ends before the blank it was broken at.
    assert_eq!(&words[end..=end], " ");
    key(Some(&mut memory), &text, &mut editor, stroke(Key::Down));
    assert_eq!(caret_line(&text, &memory, &editor), 1);
    key(Some(&mut memory), &text, &mut editor, stroke(Key::Home));
    assert_eq!(caret_line(&text, &memory, &editor), 1);
    assert_eq!(editor.caret(), end + 1);
    key(Some(&mut memory), &text, &mut editor, stroke(Key::Up));
    assert_eq!(editor.caret(), 0);
}

#[test]
fn end_stops_before_a_line_break_of_the_text() {
    let text = Typesetter::new().unwrap();
    let mut memory = drawn(1000.0);
    let mut editor = note(VERSE, 2);
    key(Some(&mut memory), &text, &mut editor, stroke(Key::End));
    assert_eq!(editor.caret(), FIRST_END);
    let mut windows = note("een\r\ntwee", 1);
    key(Some(&mut memory), &text, &mut windows, stroke(Key::End));
    assert_eq!(windows.caret(), 3);
}

#[test]
fn one_press_puts_the_caret_and_more_take_the_word_and_the_line() {
    let mut editor = note(VERSE, 0);
    press(&mut editor, 6, Phase::Down, 1, false);
    assert_eq!(editor.selection(), 6..6);
    press(&mut editor, 6, Phase::Down, 2, false);
    assert_eq!(editor.selection(), 4..9);
    press(&mut editor, 6, Phase::Down, 3, false);
    assert_eq!(editor.selection(), 0..FIRST_END);
    // In a field of one line, the line is everything.
    let mut title = Editor::with_text(Mode::SingleLine, "melk en brood");
    press(&mut title, 6, Phase::Down, 3, false);
    assert_eq!(title.selection(), 0..13);
}

#[test]
fn dragging_and_shift_stretch_the_selection_from_where_it_began() {
    let mut editor = note(VERSE, 0);
    press(&mut editor, 4, Phase::Down, 1, false);
    press(&mut editor, 9, Phase::Drag, 1, false);
    assert_eq!((editor.anchor(), editor.caret()), (4, 9));
    press(&mut editor, 9, Phase::Up, 1, false);
    assert_eq!(editor.selection(), 4..9);
    press(&mut editor, 2, Phase::Down, 1, true);
    assert_eq!((editor.anchor(), editor.caret()), (4, 2));
}

#[test]
fn a_point_of_the_panel_is_a_place_in_the_text() {
    let text = Typesetter::new().unwrap();
    let mut memory = drawn(1000.0);
    memory.origin = Point::new(40.0, 10.0);
    let layout = memory.layout(&text, VERSE).unwrap();
    let line = layout.line_height();
    let third = layout.caret(SHORT_END - 1).unwrap().left();
    let mut editor = note(VERSE, 0);
    let at = Point::new(40.0 + third + 0.5, 10.0 + 1.5 * line);
    let pointed = Pointed {
        at,
        phase: Phase::Down,
        clicks: 1,
    };
    point(&memory, &text, &mut editor, pointed, false);
    assert_eq!(editor.caret(), SHORT_END - 1);
    let twice = Pointed {
        clicks: 2,
        ..pointed
    };
    point(&memory, &text, &mut editor, twice, false);
    assert_eq!(editor.selection(), FIRST_END + 1..SHORT_END);
}
