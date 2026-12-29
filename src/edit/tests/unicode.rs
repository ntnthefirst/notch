//! Key sequences in text where one character is several code points.

use super::Key::{
    Backspace, Click, Delete, DoubleClick, Enter, Erase, Go, Paste, Shift, ShiftClick, Type,
};
use super::Motion::{Down, Left, LineEnd, Right, Up, WordLeft, WordRight};
use super::*;

#[test]
fn dutch_accents_move_and_delete_as_one_letter() {
    check(&[
        ("één|", &[Backspace], "éé|"),
        ("één|", &[Go(Left), Go(Left)], "é|én"),
        ("|één", &[Delete], "|én"),
        ("|één", &[Shift(Right), Shift(Right)], "^éé|n"),
        ("reë|el", &[Backspace], "re|el"),
        ("|\u{133}sje", &[Go(Right)], "\u{133}|sje"),
        ("coöperatie|", &[Go(WordLeft)], "|coöperatie"),
        ("|zo'n coöperatie", &[Go(WordRight)], "zo'n |coöperatie"),
        ("auto's|", &[Erase(WordLeft)], "|"),
        ("'s |avonds", &[Erase(WordLeft)], "'|avonds"),
    ]);
}

#[test]
fn loose_accents_stay_with_their_letter() {
    check(&[
        (
            "e\u{301}e\u{301}n|",
            &[Go(Left), Go(Left)],
            "e\u{301}|e\u{301}n",
        ),
        ("|e\u{301}e\u{301}n", &[Go(Right)], "e\u{301}|e\u{301}n"),
        ("e\u{301}|", &[Backspace], "|"),
        ("|e\u{301}n", &[Delete], "|n"),
        ("|e\u{301}n", &[Shift(Right)], "^e\u{301}|n"),
        ("coo\u{308}|peratie", &[Go(Left)], "co|o\u{308}peratie"),
        ("coo\u{308}|peratie", &[Backspace], "co|peratie"),
        ("nai\u{308}ve|", &[Shift(WordLeft)], "|nai\u{308}ve^"),
        ("a\u{301}\u{323}|", &[Backspace], "|"),
        ("cafe\u{301}|", &[Go(Left), Type("x")], "cafx|e\u{301}"),
    ]);
}

#[test]
fn emoji_sequences_are_one_keystroke_wide() {
    check(&[
        (
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}|",
            &[Backspace],
            "|",
        ),
        (
            "a|\u{1f468}\u{200d}\u{1f469}b",
            &[Go(Right)],
            "a\u{1f468}\u{200d}\u{1f469}|b",
        ),
        (
            "a\u{1f468}\u{200d}\u{1f469}|b",
            &[Shift(Left)],
            "a|\u{1f468}\u{200d}\u{1f469}^b",
        ),
        ("|\u{1f44d}\u{1f3fd}!", &[Delete], "|!"),
        ("\u{2764}\u{fe0f}|", &[Go(Left)], "|\u{2764}\u{fe0f}"),
        ("1\u{fe0f}\u{20e3}2|", &[Go(Left), Backspace], "|2"),
        (
            "x\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}|",
            &[Backspace],
            "x|",
        ),
    ]);
}

#[test]
fn flags_go_two_halves_at_a_time() {
    check(&[
        (
            "\u{1f1e7}\u{1f1ea}\u{1f1f3}\u{1f1f1}|",
            &[Go(Left)],
            "\u{1f1e7}\u{1f1ea}|\u{1f1f3}\u{1f1f1}",
        ),
        (
            "\u{1f1e7}\u{1f1ea}\u{1f1f3}\u{1f1f1}|",
            &[Backspace],
            "\u{1f1e7}\u{1f1ea}|",
        ),
        (
            "|\u{1f1e7}\u{1f1ea}\u{1f1f3}\u{1f1f1}",
            &[Delete],
            "|\u{1f1f3}\u{1f1f1}",
        ),
        (
            "|\u{1f1e7}\u{1f1ea}\u{1f1f3}\u{1f1f1}",
            &[Shift(Right), Shift(Right)],
            "^\u{1f1e7}\u{1f1ea}\u{1f1f3}\u{1f1f1}|",
        ),
    ]);
}

#[test]
fn a_click_inside_a_character_lands_before_it() {
    check(&[
        ("\u{1f600}a|", &[Click(2)], "|\u{1f600}a"),
        ("e\u{301}n|", &[Click(1)], "|e\u{301}n"),
        ("e\u{301}n|", &[Click(2)], "|e\u{301}n"),
        (
            "\u{1f1e7}\u{1f1ea}|",
            &[Click(0), ShiftClick(4)],
            "|\u{1f1e7}\u{1f1ea}",
        ),
        (
            "a\u{1f468}\u{200d}\u{1f469}|",
            &[Click(5)],
            "a|\u{1f468}\u{200d}\u{1f469}",
        ),
        (
            "x \u{1f468}\u{200d}\u{1f469}\u{1f600} y|",
            &[DoubleClick(4)],
            "x ^\u{1f468}\u{200d}\u{1f469}|\u{1f600} y",
        ),
    ]);
}

#[test]
fn the_caret_steps_out_of_a_character_that_forms_around_it() {
    check(&[
        // A letter typed before a loose accent takes the accent.
        ("|\u{301}", &[Type("e")], "e\u{301}|"),
        // An accent typed behind a letter joins it.
        ("e|", &[Type("\u{301}")], "e\u{301}|"),
        ("e|", &[Type("\u{301}"), Backspace], "|"),
        // Half a flag typed before another half makes a flag.
        ("|\u{1f1ea}", &[Type("\u{1f1e7}")], "\u{1f1e7}\u{1f1ea}|"),
        // Deleting what kept two halves apart does the same.
        ("\u{1f1e7}a|\u{1f1ea}", &[Backspace], "\u{1f1e7}\u{1f1ea}|"),
        // A joiner pasted between two people makes them a couple.
        (
            "\u{1f468}|\u{1f469}",
            &[Paste("\u{200d}")],
            "\u{1f468}\u{200d}\u{1f469}|",
        ),
        // A line feed typed behind a carriage return completes the pair.
        ("a\r|b", &[Enter, Go(Left)], "a|\r\nb"),
    ]);
}

#[test]
fn an_emoji_typed_one_code_point_at_a_time_grows_in_place() {
    let mut editor = note("a|b");
    for part in [
        "\u{1f468}",
        "\u{200d}",
        "\u{1f469}",
        "\u{200d}",
        "\u{1f467}",
    ] {
        assert!(editor.insert(part));
        assert_sound(&editor);
    }
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    assert_eq!(picture(&editor), format!("a{family}|b"));
    editor.move_caret(Left, false);
    assert_eq!(picture(&editor), format!("a|{family}b"));
    // One undo takes the whole family back.
    editor.move_caret(Right, false);
    assert!(editor.undo());
    assert_eq!(picture(&editor), "a|b");
}

#[test]
fn columns_are_counted_in_characters() {
    check(&[
        (
            "e\u{301}e\u{301}|\nabc",
            &[Go(Down)],
            "e\u{301}e\u{301}\nab|c",
        ),
        (
            "e\u{301}e\u{301}\nab|c",
            &[Go(Up)],
            "e\u{301}e\u{301}|\nabc",
        ),
        (
            "\u{1f1e7}\u{1f1ea}x\nab|",
            &[Go(Up)],
            "\u{1f1e7}\u{1f1ea}x|\nab",
        ),
        (
            "\u{1f1e7}\u{1f1ea}x\na|b",
            &[Go(Up)],
            "\u{1f1e7}\u{1f1ea}|x\nab",
        ),
        ("één|\nabcd", &[Go(Down)], "één\nabc|d"),
        ("|één\r\nabcd", &[Go(LineEnd), Go(Down)], "één\r\nabc|d"),
    ]);
}

#[test]
fn other_scripts_keep_their_marks_while_editing() {
    check(&[
        // Hindi: a consonant with its vowel sign.
        ("\u{915}\u{93f}|", &[Backspace], "|"),
        (
            "\u{915}\u{93f}\u{915}|",
            &[Go(Left), Go(Left)],
            "|\u{915}\u{93f}\u{915}",
        ),
        // Korean: a syllable written as three loose letters.
        (
            "\u{1112}\u{1161}\u{11ab}|",
            &[Go(Left)],
            "|\u{1112}\u{1161}\u{11ab}",
        ),
        // Arabic: a letter with a vowel sign.
        (
            "\u{628}\u{64e}|\u{628}",
            &[Go(Left)],
            "|\u{628}\u{64e}\u{628}",
        ),
    ]);
}
