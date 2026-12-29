//! The selection against what Explorer does with the same clicks and keys.

use super::*;
use crate::shelf::model::{Facts, Shelf};

/// A shelf with files a to e, in that order, and their ids.
fn shelf() -> (Shelf, [ItemId; 5]) {
    let mut shelf = Shelf::default();
    let facts = Some(Facts {
        folder: false,
        size: Some(1),
    });
    let files =
        ["a", "b", "c", "d", "e"].map(|name| (format!("C:\\files\\{name}.txt").into(), facts));
    let kept = shelf.keep(files, 0);
    let ids: [ItemId; 5] = kept.added.try_into().unwrap();
    (shelf, ids)
}

fn selected(shelf: &Shelf) -> String {
    shelf
        .selected()
        .map(|item| item.name.trim_end_matches(".txt"))
        .collect()
}

fn focused(shelf: &Shelf) -> &str {
    shelf
        .focused()
        .map_or("", |item| item.name.trim_end_matches(".txt"))
}

#[test]
fn a_click_selects_one_file() {
    let (mut shelf, [a, b, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    assert_eq!(selected(&shelf), "a");
    shelf.click(b, Mods::NONE);
    assert_eq!(selected(&shelf), "b");
    assert_eq!(focused(&shelf), "b");
}

#[test]
fn ctrl_click_adds_and_takes_away_one_file() {
    let (mut shelf, [a, _, c, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(c, Mods::CTRL);
    assert_eq!(selected(&shelf), "ac");
    shelf.click(a, Mods::CTRL);
    assert_eq!(selected(&shelf), "c");
    shelf.click(c, Mods::CTRL);
    assert_eq!(selected(&shelf), "");
    assert_eq!(shelf.selected_count(), 0);
}

#[test]
fn shift_click_selects_the_stretch_from_the_anchor() {
    let (mut shelf, [a, b, _, d, e]) = shelf();
    shelf.click(b, Mods::NONE);
    shelf.click(d, Mods::SHIFT);
    assert_eq!(selected(&shelf), "bcd");
    // The anchor stays, so the stretch can be redone the other way.
    shelf.click(a, Mods::SHIFT);
    assert_eq!(selected(&shelf), "ab");
    shelf.click(e, Mods::SHIFT);
    assert_eq!(selected(&shelf), "bcde");
}

#[test]
fn shift_click_drops_what_was_selected_outside_the_stretch() {
    let (mut shelf, [a, _, c, d, e]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(e, Mods::CTRL);
    shelf.click(c, Mods::CTRL);
    shelf.click(d, Mods::SHIFT);
    assert_eq!(selected(&shelf), "cd");
}

#[test]
fn ctrl_shift_click_adds_the_stretch_to_the_selection() {
    let (mut shelf, [a, _, c, _, e]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(c, Mods::CTRL);
    shelf.click(e, Mods::CTRL_SHIFT);
    assert_eq!(selected(&shelf), "acde");
}

#[test]
fn shift_click_without_an_anchor_starts_at_the_first_file() {
    let (mut shelf, [_, _, c, ..]) = shelf();
    shelf.click(c, Mods::SHIFT);
    assert_eq!(selected(&shelf), "abc");
}

#[test]
fn a_ctrl_click_moves_the_anchor() {
    let (mut shelf, [a, _, c, _, e]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(c, Mods::CTRL);
    shelf.click(e, Mods::SHIFT);
    assert_eq!(selected(&shelf), "cde");
}

#[test]
fn select_all_and_clear() {
    let (mut shelf, _) = shelf();
    shelf.select_all();
    assert_eq!(selected(&shelf), "abcde");
    assert_eq!(shelf.selected_count(), 5);
    shelf.clear_selection();
    assert_eq!(selected(&shelf), "");
}

#[test]
fn a_press_beside_the_files_clears_unless_a_key_is_held() {
    let (mut shelf, [a, b, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(b, Mods::CTRL);
    shelf.press_beside(Mods::CTRL);
    assert_eq!(selected(&shelf), "ab");
    shelf.press_beside(Mods::SHIFT);
    assert_eq!(selected(&shelf), "ab");
    shelf.press_beside(Mods::NONE);
    assert_eq!(selected(&shelf), "");
}

#[test]
fn a_press_on_a_selected_file_keeps_the_selection_until_release() {
    let (mut shelf, [a, b, c, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(c, Mods::SHIFT);
    shelf.press(b, Mods::NONE);
    // Still whole, so that it can be dragged away as it is.
    assert_eq!(selected(&shelf), "abc");
    shelf.release();
    assert_eq!(selected(&shelf), "b");
}

#[test]
fn a_ctrl_press_on_a_selected_file_deselects_on_release() {
    let (mut shelf, [a, b, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(b, Mods::CTRL);
    shelf.press(a, Mods::CTRL);
    assert_eq!(selected(&shelf), "ab");
    shelf.release();
    assert_eq!(selected(&shelf), "b");
}

#[test]
fn a_press_on_an_unselected_file_selects_at_once() {
    let (mut shelf, [a, b, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.press(b, Mods::NONE);
    assert_eq!(selected(&shelf), "b");
    shelf.release();
    assert_eq!(selected(&shelf), "b");
}

#[test]
fn a_release_without_a_press_does_nothing() {
    let (mut shelf, [a, b, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(b, Mods::CTRL);
    shelf.release();
    assert_eq!(selected(&shelf), "ab");
}

#[test]
fn another_action_calls_off_what_a_press_left_for_the_release() {
    let (mut shelf, [a, b, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.click(b, Mods::CTRL);
    shelf.press(a, Mods::NONE);
    shelf.select_all();
    shelf.release();
    assert_eq!(selected(&shelf), "abcde");
}

#[test]
fn a_press_on_a_file_that_is_not_there_changes_nothing() {
    let (mut shelf, [a, b, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.remove(&[b]);
    shelf.click(b, Mods::NONE);
    assert_eq!(selected(&shelf), "a");
    assert_eq!(focused(&shelf), "a");
}

#[test]
fn arrow_keys_move_the_selection() {
    let (mut shelf, [_, b, ..]) = shelf();
    shelf.click(b, Mods::NONE);
    shelf.step(Move::By(1), Mods::NONE);
    assert_eq!(selected(&shelf), "c");
    shelf.step(Move::By(-2), Mods::NONE);
    assert_eq!(selected(&shelf), "a");
    shelf.step(Move::By(-1), Mods::NONE);
    assert_eq!(selected(&shelf), "a");
    shelf.step(Move::Last, Mods::NONE);
    assert_eq!(selected(&shelf), "e");
    shelf.step(Move::By(3), Mods::NONE);
    assert_eq!(selected(&shelf), "e");
    shelf.step(Move::First, Mods::NONE);
    assert_eq!(selected(&shelf), "a");
}

#[test]
fn the_first_key_lands_on_an_end() {
    let (mut shelf, _) = shelf();
    shelf.step(Move::By(1), Mods::NONE);
    assert_eq!(selected(&shelf), "a");

    let (mut shelf, _) = self::shelf();
    shelf.step(Move::By(-1), Mods::NONE);
    assert_eq!(selected(&shelf), "e");
}

#[test]
fn shift_with_arrow_keys_stretches_from_the_anchor() {
    let (mut shelf, [_, _, c, ..]) = shelf();
    shelf.click(c, Mods::NONE);
    shelf.step(Move::By(1), Mods::SHIFT);
    shelf.step(Move::By(1), Mods::SHIFT);
    assert_eq!(selected(&shelf), "cde");
    shelf.step(Move::By(-3), Mods::SHIFT);
    assert_eq!(selected(&shelf), "bc");
    shelf.step(Move::First, Mods::SHIFT);
    assert_eq!(selected(&shelf), "abc");
    assert_eq!(focused(&shelf), "a");
}

#[test]
fn ctrl_with_arrow_keys_moves_only_the_focus() {
    let (mut shelf, [a, ..]) = shelf();
    shelf.click(a, Mods::NONE);
    shelf.step(Move::By(2), Mods::CTRL);
    assert_eq!(selected(&shelf), "a");
    assert_eq!(focused(&shelf), "c");
    shelf.toggle_focused();
    assert_eq!(selected(&shelf), "ac");
    shelf.toggle_focused();
    assert_eq!(selected(&shelf), "a");
}

#[test]
fn keys_do_nothing_on_an_empty_shelf() {
    let mut shelf = Shelf::default();
    shelf.step(Move::By(1), Mods::NONE);
    shelf.step(Move::Last, Mods::SHIFT);
    shelf.toggle_focused();
    shelf.select_all();
    assert_eq!(shelf.selected_count(), 0);
    assert!(shelf.focused().is_none());
}

#[test]
fn selecting_named_files_follows_shelf_order() {
    let (mut shelf, [a, _, c, d, _]) = shelf();
    shelf.select(&[d, a, c]);
    assert_eq!(selected(&shelf), "acd");
    assert_eq!(focused(&shelf), "a");
    shelf.step(Move::By(1), Mods::SHIFT);
    assert_eq!(selected(&shelf), "ab");
}

#[test]
fn removed_files_leave_the_selection_and_the_focus_moves_up() {
    let (mut shelf, [_, b, c, d, _]) = shelf();
    shelf.click(b, Mods::NONE);
    shelf.click(d, Mods::SHIFT);
    shelf.click(c, Mods::CTRL);
    // b and d are selected, the focus is on c.
    assert_eq!(selected(&shelf), "bd");
    shelf.remove(&[b, c]);
    assert_eq!(selected(&shelf), "d");
    // d took the place of c.
    assert_eq!(focused(&shelf), "d");
}

#[test]
fn the_focus_falls_back_to_the_last_file() {
    let (mut shelf, [_, _, _, d, e]) = shelf();
    shelf.click(e, Mods::NONE);
    shelf.remove(&[d, e]);
    assert_eq!(selected(&shelf), "");
    assert_eq!(focused(&shelf), "c");
    shelf.step(Move::By(-1), Mods::NONE);
    assert_eq!(selected(&shelf), "b");
}

#[test]
fn a_stretch_after_its_anchor_was_removed_starts_at_the_focus() {
    let (mut shelf, [_, b, _, d, _]) = shelf();
    shelf.click(b, Mods::NONE);
    shelf.remove(&[b]);
    // The focus moved to c, which took the place of b.
    shelf.click(d, Mods::SHIFT);
    assert_eq!(selected(&shelf), "cd");
}
