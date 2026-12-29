//! Long random sessions: whatever is pressed, the field stays sound and
//! undo leads all the way back.

use super::*;

/// Pieces a session types and pastes: plain words, accents written both
/// ways, emoji sequences, flags, loose marks and every kind of line break.
const PIECES: [&str; 20] = [
    "a",
    " ",
    "de",
    "\u{e9}",
    "e\u{301}",
    "\u{301}",
    "\u{133}s",
    "zo'n",
    "\n",
    "\r\n",
    "\r",
    "\t",
    "\u{1f1e7}",
    "\u{1f1ea}",
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
    "\u{200d}",
    "\u{1f44d}\u{1f3fd}",
    "1\u{fe0f}\u{20e3}",
    "\u{d55c}\u{11ab}",
    "co\u{f6}peratie, (e-mail)!",
];

const MOTIONS: [Motion; 10] = [
    Motion::Left,
    Motion::Right,
    Motion::WordLeft,
    Motion::WordRight,
    Motion::Up,
    Motion::Down,
    Motion::LineStart,
    Motion::LineEnd,
    Motion::TextStart,
    Motion::TextEnd,
];

/// A small generator of numbers that gives the same session every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % sides
    }

    fn piece(&mut self) -> &'static str {
        PIECES[self.roll(PIECES.len())]
    }

    fn motion(&mut self) -> Motion {
        MOTIONS[self.roll(MOTIONS.len())]
    }
}

/// Does one random thing to the field.
fn act(editor: &mut Editor, dice: &mut Dice) {
    let anywhere = editor.len() + 2;
    match dice.roll(16) {
        0..=3 => {
            editor.insert(dice.piece());
        }
        4 => {
            editor.paste(&[dice.piece(), dice.piece(), dice.piece()].concat());
        }
        5 => {
            editor.backspace();
        }
        6 => {
            editor.delete();
        }
        7 => {
            let motion = dice.motion();
            editor.delete_to(motion);
        }
        8..=9 => editor.move_caret(dice.motion(), false),
        10 => editor.move_caret(dice.motion(), true),
        11 => editor.set_caret(dice.roll(anywhere), dice.roll(2) == 0),
        12 => editor.select_word_at(dice.roll(anywhere)),
        13 => {
            editor.cut();
        }
        14 => {
            let from = dice.roll(anywhere);
            let to = dice.roll(anywhere);
            editor.replace(from..to, dice.piece());
        }
        _ => compose(editor, dice),
    }
}

/// A composition with a few updates, then committed, cancelled or left to
/// whatever comes next.
fn compose(editor: &mut Editor, dice: &mut Dice) {
    for _ in 0..=dice.roll(3) {
        let text = dice.piece();
        editor.set_composition(text, Some(dice.roll(text.len() + 2)));
        assert_sound(editor);
    }
    match dice.roll(4) {
        0 => {
            editor.commit_composition(Some(dice.piece()));
        }
        1 => {
            editor.commit_composition(None);
        }
        2 => {
            editor.cancel_composition();
        }
        _ => {}
    }
}

#[test]
fn random_sessions_keep_the_field_sound() {
    for seed in 0..40 {
        let mut dice = Dice(seed);
        let mut editor = note("e\u{301}e\u{301}n\r\n\u{1f1e7}\u{1f1ea} klaar|");
        for step in 0..300 {
            act(&mut editor, &mut dice);
            assert_sound(&editor);
            if dice.roll(25) == 0 {
                editor.undo();
                assert_sound(&editor);
            }
            assert!(editor.len() < 20_000, "seed {seed}, step {step}");
        }
    }
}

#[test]
fn random_sessions_undo_to_the_start_and_redo_to_the_end() {
    for seed in 100..130 {
        let mut dice = Dice(seed);
        let start = "Boodschappen\r\n[ ] melk\n[x] bro\u{308}d\n";
        let mut editor = Editor::with_text(Mode::MultiLine, start);
        // Few enough steps that undo remembers all of them.
        for _ in 0..120 {
            act(&mut editor, &mut dice);
        }
        editor.commit_composition(None);
        let end = editor.text().to_owned();
        let mut steps = 0;
        while editor.undo() {
            assert_sound(&editor);
            steps += 1;
        }
        assert_eq!(editor.text(), start, "seed {seed}");
        for _ in 0..steps {
            assert!(editor.redo());
            assert_sound(&editor);
        }
        assert!(!editor.redo());
        assert_eq!(editor.text(), end, "seed {seed}");
    }
}

#[test]
fn random_sessions_in_one_line_never_break_it() {
    for seed in 200..220 {
        let mut dice = Dice(seed);
        let mut editor = Editor::new(Mode::SingleLine).with_max_bytes(64);
        for _ in 0..300 {
            act(&mut editor, &mut dice);
            assert_sound(&editor);
            assert!(!editor.text().contains(['\n', '\r', '\t']));
            assert!(editor.len() <= 64);
            assert_eq!(editor.line_starts(), [0]);
        }
    }
}
