//! Tables of key sequences in ordinary text.

use super::Key::{
    All, Backspace, Click, Cut, Delete, DoubleClick, Enter, Erase, Go, Paste, Shift, ShiftClick,
    Type,
};
use super::Motion::{
    Down, Left, LineEnd, LineStart, Right, TextEnd, TextStart, Up, WordLeft, WordRight,
};
use super::*;

#[test]
fn typing_goes_in_at_the_caret() {
    check(&[
        ("|", &[Type("hallo")], "hallo|"),
        ("|", &[Type("h"), Type("o"), Type("i")], "hoi|"),
        ("hal|lo", &[Type("x")], "halx|lo"),
        ("|lo", &[Type("hal")], "hal|lo"),
        ("a|", &[Type("")], "a|"),
        ("a|b", &[Type(" "), Type("en"), Type(" ")], "a en |b"),
    ]);
}

#[test]
fn arrows_move_one_character_and_stop_at_the_ends() {
    check(&[
        ("hallo|", &[Go(Left), Go(Left)], "hal|lo"),
        ("hal|lo", &[Go(Right)], "hall|o"),
        ("|ab", &[Go(Left)], "|ab"),
        ("ab|", &[Go(Right)], "ab|"),
        ("|", &[Go(Left), Go(Right), Go(Up), Go(Down)], "|"),
        ("a\n|b", &[Go(Left)], "a|\nb"),
        ("a|\nb", &[Go(Right)], "a\n|b"),
    ]);
}

#[test]
fn shift_stretches_the_selection_from_where_it_began() {
    check(&[
        ("a|bcd", &[Shift(Right), Shift(Right)], "a^bc|d"),
        ("abc|d", &[Shift(Left), Shift(Left)], "a|bc^d"),
        ("a^bc|d", &[Shift(Left)], "a^b|cd"),
        ("a^b|cd", &[Shift(Left), Shift(Left)], "|a^bcd"),
        ("a^bc|d", &[Shift(LineEnd)], "a^bcd|"),
        ("a^bc|d", &[Shift(LineStart)], "|a^bcd"),
        // Back to where it began: nothing is selected any more.
        ("a|bcd", &[Shift(Right), Shift(Left)], "a|bcd"),
        ("ab|cd", &[All], "^abcd|"),
        ("|", &[All], "|"),
    ]);
}

#[test]
fn an_arrow_lets_go_of_a_selection_at_its_own_side() {
    check(&[
        ("a^bc|d", &[Go(Left)], "a|bcd"),
        ("a^bc|d", &[Go(Right)], "abc|d"),
        ("a|bc^d", &[Go(Left)], "a|bcd"),
        ("a|bc^d", &[Go(Right)], "abc|d"),
        // Only the next press moves on.
        ("a^bc|d", &[Go(Left), Go(Left)], "|abcd"),
        // Other keys move from the caret.
        ("a^bc|d", &[Go(LineStart)], "|abcd"),
        ("a^bc|d", &[Go(LineEnd)], "abcd|"),
        ("a|bc^d", &[Go(TextEnd)], "abcd|"),
        ("een ^twee| drie", &[Go(WordLeft)], "een |twee drie"),
    ]);
}

#[test]
fn typing_and_deleting_replace_a_selection() {
    check(&[
        ("a^bc|d", &[Type("X")], "aX|d"),
        ("a|bc^d", &[Type("X")], "aX|d"),
        ("a^bc|d", &[Backspace], "a|d"),
        ("a^bc|d", &[Delete], "a|d"),
        ("a|bc^d", &[Backspace], "a|d"),
        ("a^bc|d", &[Enter], "a\n|d"),
        ("a^bc|d", &[Paste("12345")], "a12345|d"),
        ("^abcd|", &[Type("x")], "x|"),
        // With a selection, deleting a word deletes just the selection.
        ("een ^tw|ee", &[Erase(WordLeft)], "een |ee"),
    ]);
}

#[test]
fn backspace_and_delete_take_one_character() {
    check(&[
        ("ab|c", &[Backspace], "a|c"),
        ("ab|c", &[Delete], "ab|"),
        ("|ab", &[Backspace], "|ab"),
        ("ab|", &[Delete], "ab|"),
        ("a\n|b", &[Backspace], "a|b"),
        ("a|\nb", &[Delete], "a|b"),
        ("abc|", &[Backspace, Backspace, Backspace, Backspace], "|"),
        ("|abc", &[Delete, Delete, Delete, Delete], "|"),
    ]);
}

#[test]
fn ctrl_moves_and_deletes_by_word() {
    check(&[
        ("een twee| drie", &[Go(WordLeft)], "een |twee drie"),
        ("een |twee drie", &[Go(WordRight)], "een twee |drie"),
        ("een |twee drie", &[Shift(WordRight)], "een ^twee |drie"),
        (
            "een twee drie|",
            &[Shift(WordLeft), Shift(WordLeft)],
            "een |twee drie^",
        ),
        ("een twee drie|", &[Erase(WordLeft)], "een twee |"),
        ("een twee |", &[Erase(WordLeft)], "een |"),
        ("een |twee drie", &[Erase(WordRight)], "een |drie"),
        ("|een", &[Erase(WordLeft)], "|een"),
        ("een|", &[Erase(WordRight)], "een|"),
    ]);
}

#[test]
fn home_and_end_stay_on_the_line() {
    check(&[
        ("een\ntw|ee\ndrie", &[Go(LineStart)], "een\n|twee\ndrie"),
        ("een\ntw|ee\ndrie", &[Go(LineEnd)], "een\ntwee|\ndrie"),
        ("een\n|twee", &[Go(LineStart)], "een\n|twee"),
        ("een|\ntwee", &[Go(LineEnd)], "een|\ntwee"),
        (
            "een\n|\ntwee",
            &[Go(LineStart), Go(LineEnd)],
            "een\n|\ntwee",
        ),
        ("een\ntw|ee\ndrie", &[Go(TextStart)], "|een\ntwee\ndrie"),
        ("een\ntw|ee\ndrie", &[Go(TextEnd)], "een\ntwee\ndrie|"),
        ("een\ntw|ee\ndrie", &[Shift(TextStart)], "|een\ntw^ee\ndrie"),
        ("een\ntw|ee\ndrie", &[Shift(TextEnd)], "een\ntw^ee\ndrie|"),
        ("een twee|", &[Erase(LineStart)], "|"),
        ("een| twee\ndrie", &[Erase(LineEnd)], "een|\ndrie"),
        ("een\ntw|ee", &[Erase(LineStart)], "een\n|ee"),
    ]);
}

#[test]
fn up_and_down_keep_the_column() {
    check(&[
        ("een\ntw|ee\ndrie", &[Go(Up)], "ee|n\ntwee\ndrie"),
        ("een\ntw|ee\ndrie", &[Go(Down)], "een\ntwee\ndr|ie"),
        ("een\ntw|ee\ndrie", &[Shift(Down)], "een\ntw^ee\ndr|ie"),
        ("een\ntw|ee\ndrie", &[Shift(Up)], "ee|n\ntw^ee\ndrie"),
        // On the first and the last line they go to the very ends.
        ("ee|n\ntwee", &[Go(Up)], "|een\ntwee"),
        ("een\ntw|ee", &[Go(Down)], "een\ntwee|"),
        ("ab|c", &[Shift(Up)], "|ab^c"),
        ("ab|c", &[Shift(Down)], "ab^c|"),
    ]);
}

#[test]
fn the_column_survives_a_short_line() {
    let poem = "lange regel|\nkort\nlange regel";
    check(&[
        (poem, &[Go(Down)], "lange regel\nkort|\nlange regel"),
        (
            poem,
            &[Go(Down), Go(Down)],
            "lange regel\nkort\nlange regel|",
        ),
        (poem, &[Go(Down), Go(Down), Go(Up), Go(Up)], poem),
        // Any other movement makes the caret forget where it came from.
        (
            poem,
            &[Go(Down), Go(Left), Go(Down)],
            "lange regel\nkort\nlan|ge regel",
        ),
        (
            poem,
            &[Go(Down), Click(16), Go(Down)],
            "lange regel\nkort\nlang|e regel",
        ),
        ("a\n\nb|", &[Go(Up)], "a\n|\nb"),
        ("a\n\nb|", &[Go(Up), Go(Up)], "a|\n\nb"),
        // Typing forgets it too.
        (
            poem,
            &[Go(Down), Type("er"), Go(Down)],
            "lange regel\nkorter\nlange |regel",
        ),
    ]);
}

#[test]
fn enter_starts_a_line() {
    check(&[
        ("ab|cd", &[Enter], "ab\n|cd"),
        ("|", &[Enter, Enter], "\n\n|"),
        ("ab|", &[Enter, Type("cd")], "ab\ncd|"),
    ]);
}

#[test]
fn cut_and_paste_work_on_plain_strings() {
    check(&[
        ("a^bc|d", &[Cut], "a|d"),
        ("a^bc|d", &[Cut, Go(TextEnd), Paste("XY")], "adXY|"),
        ("a|d", &[Cut], "a|d"),
        (
            "|",
            &[Paste("een\r\ntwee\rdrie\nvier")],
            "een\ntwee\ndrie\nvier|",
        ),
        ("a|b", &[Paste("")], "a|b"),
    ]);
    let mut editor = note("a^bc|d");
    assert_eq!(editor.copy(), Some("bc"));
    assert_eq!(editor.cut().as_deref(), Some("bc"));
    assert_eq!(editor.copy(), None);
    assert_eq!(editor.cut(), None);
    assert!(editor.paste("bc"));
    assert_eq!(picture(&editor), "abc|d");
}

#[test]
fn clicks_place_the_caret_and_select() {
    check(&[
        ("abc|", &[Click(1)], "a|bc"),
        ("abc|", &[Click(1), ShiftClick(3)], "a^bc|"),
        ("abc|", &[Click(2), ShiftClick(0)], "|ab^c"),
        ("a^bc|", &[Click(0)], "|abc"),
        ("ab|", &[Click(99)], "ab|"),
        ("een twee|", &[DoubleClick(1)], "^een| twee"),
        ("een twee|", &[DoubleClick(3)], "^een| twee"),
        ("een twee|", &[DoubleClick(5), Type("drie")], "een drie|"),
    ]);
}

#[test]
fn a_windows_line_end_in_a_note_is_one_character() {
    check(&[
        ("a|\r\nb", &[Go(Right)], "a\r\n|b"),
        ("a\r\n|b", &[Go(Left)], "a|\r\nb"),
        ("a\r\n|b", &[Backspace], "a|b"),
        ("a|\r\nb", &[Delete], "a|b"),
        ("a|\r\nb", &[Shift(Right)], "a^\r\n|b"),
        ("a\r\nb|", &[Go(Up)], "a|\r\nb"),
        ("|a\r\nb", &[Go(Down)], "a\r\n|b"),
        ("|a\r\nb", &[Go(LineEnd)], "a|\r\nb"),
        ("a\r\nb|", &[Go(LineStart)], "a\r\n|b"),
        ("a\r\nb|", &[Go(WordLeft), Go(WordLeft)], "a|\r\nb"),
        // A click between the two halves lands before the pair.
        ("a\r\nb|", &[Click(2)], "a|\r\nb"),
        ("a\r\nb|", &[Click(0), ShiftClick(2)], "^a|\r\nb"),
        // What is typed next to it leaves it alone.
        ("a|\r\nb", &[Enter], "a\n|\r\nb"),
    ]);
}
