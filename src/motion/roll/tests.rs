use super::RollDirection::{Down, Up};
use super::*;
use crate::theme::motion::{ROLL_STAGGER, ROLL_STAGGER_LIMIT};

fn cell(from: Option<char>, to: Option<char>) -> Cell {
    Cell { from, to }
}

/// Which cells move, from left to right.
fn moving(roll: &Roll) -> Vec<bool> {
    roll.cells().iter().map(Cell::moves).collect()
}

/// Progress values across the whole roll, and a little beyond both ends.
fn steps() -> impl Iterator<Item = f32> {
    (-5..=105).map(|percent| percent as f32 / 100.0)
}

#[test]
fn texts_are_lined_up_from_the_right() {
    let roll = Roll::between("9:59", "10:00");
    assert_eq!(
        roll.cells(),
        [
            cell(None, Some('1')),
            cell(Some('9'), Some('0')),
            cell(Some(':'), Some(':')),
            cell(Some('5'), Some('0')),
            cell(Some('9'), Some('0')),
        ]
    );
    assert_eq!(moving(&roll), [true, true, false, true, true]);

    let shorter = Roll::between("100%", "99%");
    assert_eq!(shorter.cells()[0], cell(Some('1'), None));
    assert_eq!(moving(&shorter), [true, true, true, false]);
}

#[test]
fn only_the_characters_that_change_move() {
    assert_eq!(
        moving(&Roll::between("12:34", "12:35")),
        [false, false, false, false, true]
    );
    assert_eq!(moving(&Roll::between("41%", "42%")), [false, true, false]);
    assert_eq!(
        moving(&Roll::between("1 299", "1 300")),
        [false, false, true, true, true]
    );
    assert_eq!(
        moving(&Roll::between("\u{20ac}9", "\u{20ac}10")),
        [true, true, true]
    );
}

#[test]
fn a_number_that_grows_rolls_up_and_one_that_shrinks_rolls_down() {
    for (from, to, direction) in [
        ("41", "42", Up),
        ("42", "41", Down),
        ("99", "100", Up),
        ("100", "99", Down),
        ("0:59", "1:00", Up),
        ("1:00", "0:59", Down),
        ("007", "8", Up),
        ("08", "007", Down),
        ("1 299", "1 300", Up),
        ("3,5 km", "3,4 km", Down),
        ("-2\u{b0}", "-3\u{b0}", Down),
        ("-3\u{b0}", "-2\u{b0}", Up),
        (" -2", " -3", Down),
        ("\u{2212}5", "\u{2212}4", Up),
        ("-3", "2", Up),
        ("2", "-3", Down),
        ("-0", "0", Up),
        ("0", "-0", Up),
        ("5", "5", Up),
        ("", "7", Up),
        ("7", "", Down),
        ("none", "some", Up),
    ] {
        assert_eq!(
            Roll::between(from, to).direction(),
            direction,
            "{from} to {to}"
        );
    }
}

#[test]
fn the_direction_can_be_given_when_the_digits_mislead() {
    // A clock passing midnight moves on, though the digits get smaller.
    assert_eq!(Roll::between("23:59", "00:00").direction(), Down);
    let onward = Roll::toward("23:59", "00:00", Up);
    assert_eq!(onward.direction(), Up);
    assert_eq!(onward.cells(), Roll::between("23:59", "00:00").cells());
}

#[test]
fn a_text_that_stays_the_same_is_still() {
    assert!(Roll::between("12:34", "12:34").is_still());
    assert!(Roll::between("", "").is_still());
    assert!(Roll::between("", "").cells().is_empty());
    assert!(!Roll::between("12:34", "12:35").is_still());
    assert!(!Roll::between("9", "10").is_still());
}

#[test]
fn a_single_rolling_cell_follows_the_roll_exactly() {
    let roll = Roll::between("41", "42");
    for progress in [0.0, 0.25, 0.5, 0.9, 1.0] {
        assert_eq!(roll.cell_progress(1, progress), progress);
        // The cell that keeps its character is always done.
        assert_eq!(roll.cell_progress(0, progress), 1.0);
    }
}

#[test]
fn cells_further_left_start_later_and_all_end_together() {
    let roll = Roll::between("199", "200");
    for index in 0..3 {
        assert_eq!(roll.cell_progress(index, 0.0), 0.0);
        assert_eq!(roll.cell_progress(index, 1.0), 1.0);
    }
    // The units start at once, the hundreds two staggers later.
    assert!(roll.cell_progress(2, 0.01) > 0.0);
    assert_eq!(roll.cell_progress(1, ROLL_STAGGER), 0.0);
    assert!(roll.cell_progress(1, ROLL_STAGGER + 0.01) > 0.0);
    assert_eq!(roll.cell_progress(0, 2.0 * ROLL_STAGGER), 0.0);
    assert!(roll.cell_progress(0, 2.0 * ROLL_STAGGER + 0.01) > 0.0);
    assert!(roll.cell_progress(2, 1.0 - 2.0 * ROLL_STAGGER + 0.001) >= 1.0);

    for progress in steps() {
        let [left, middle, right] = [0, 1, 2].map(|index| roll.cell_progress(index, progress));
        assert!(
            right >= middle && middle >= left,
            "out of order at {progress}"
        );
    }
}

#[test]
fn every_cell_only_moves_forward_and_stays_in_range() {
    for (from, to) in [
        ("199", "200"),
        ("9:59", "10:00"),
        ("999999999", "1000000000"),
    ] {
        let roll = Roll::between(from, to);
        for index in 0..roll.cells().len() {
            let mut before = 0.0;
            for progress in steps() {
                let now = roll.cell_progress(index, progress);
                assert!((0.0..=1.0).contains(&now));
                assert!(
                    now >= before,
                    "{from}: cell {index} goes back at {progress}"
                );
                before = now;
            }
        }
    }
}

#[test]
fn a_cell_that_stands_still_does_not_take_a_turn() {
    // The colon does not delay the cells to its left.
    let with_colon = Roll::between("9:59", "10:00");
    let without = Roll::between("959", "1000");
    for progress in steps() {
        assert_eq!(
            with_colon.cell_progress(1, progress),
            without.cell_progress(1, progress)
        );
        assert_eq!(
            with_colon.cell_progress(0, progress),
            without.cell_progress(0, progress)
        );
    }
}

#[test]
fn with_many_digits_each_still_gets_half_the_roll() {
    let roll = Roll::between("999999999", "1000000000");
    let own_share = 1.0 - ROLL_STAGGER_LIMIT;
    // The leftmost starts when the stagger is used up, the units at once.
    assert_eq!(roll.cell_progress(0, ROLL_STAGGER_LIMIT - 0.001), 0.0);
    assert!(roll.cell_progress(0, ROLL_STAGGER_LIMIT + 0.01) > 0.0);
    assert!((roll.cell_progress(9, own_share / 2.0) - 0.5).abs() < 1e-5);
    assert!((roll.cell_progress(0, 1.0 - own_share / 2.0) - 0.5).abs() < 1e-5);
}

#[test]
fn rolling_up_the_old_leaves_at_the_top_and_the_new_comes_from_below() {
    let roll = Roll::between("41", "42");
    assert_eq!(
        roll.offsets(1, 0.0),
        Offsets {
            outgoing: 0.0,
            incoming: 1.0
        }
    );
    assert_eq!(
        roll.offsets(1, 0.25),
        Offsets {
            outgoing: -0.25,
            incoming: 0.75
        }
    );
    assert_eq!(
        roll.offsets(1, 1.0),
        Offsets {
            outgoing: -1.0,
            incoming: 0.0
        }
    );
}

#[test]
fn rolling_down_is_the_mirror_image() {
    let (up, down) = (Roll::between("41", "42"), Roll::between("42", "41"));
    for progress in steps() {
        let (a, b) = (up.offsets(1, progress), down.offsets(1, progress));
        assert_eq!((a.outgoing, a.incoming), (-b.outgoing, -b.incoming));
        // The two characters stay exactly one line apart.
        assert!((b.outgoing - b.incoming - 1.0).abs() < 1e-6);
    }
}

#[test]
fn odd_questions_get_the_finished_roll() {
    let roll = Roll::between("199", "200");
    assert_eq!(roll.cell_progress(99, 0.3), 1.0);
    assert_eq!(roll.cell_progress(0, f32::NAN), 1.0);
    assert_eq!(roll.cell_progress(0, f32::INFINITY), 1.0);
    assert_eq!(roll.cell_progress(2, f32::NEG_INFINITY), 0.0);
    assert_eq!(roll.cell_progress(2, -3.0), 0.0);
    assert_eq!(roll.cell_progress(0, 7.0), 1.0);
    assert_eq!(roll.offsets(99, 0.3).incoming, 0.0);
}
