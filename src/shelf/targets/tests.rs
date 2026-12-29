use std::path::PathBuf;

use super::*;
use crate::strings::Lang;

/// Three targets of 100 by 80 with the gap between them, starting at
/// (20, 10).
fn layout() -> Layout {
    Layout::row(Area::new(20.0, 10.0, 300.0 + 2.0 * TARGET_GAP, 80.0))
}

/// A point well inside a target.
fn inside(target: Target) -> Point {
    let area = layout().area(target);
    Point::new(area.origin.x + 50.0, area.origin.y + 40.0)
}

fn files(names: &[&str]) -> Vec<PathBuf> {
    let path = |name: &&str| PathBuf::from(format!("C:\\files\\{name}"));
    names.iter().map(path).collect()
}

fn dragging_files() -> DropZone {
    let mut zone = DropZone::default();
    assert!(zone.enter(&Offer::Files(files(&["a.png"]))));
    zone
}

#[test]
fn a_row_splits_the_width_evenly_with_gaps() {
    let layout = layout();
    let keep = layout.area(Target::Keep);
    let convert = layout.area(Target::Convert);
    let phone = layout.area(Target::Phone);
    assert_eq!(keep, Area::new(20.0, 10.0, 100.0, 80.0));
    assert_eq!(convert, Area::new(120.0 + TARGET_GAP, 10.0, 100.0, 80.0));
    assert_eq!(
        phone,
        Area::new(220.0 + 2.0 * TARGET_GAP, 10.0, 100.0, 80.0)
    );
}

#[test]
fn a_row_too_narrow_for_its_gaps_has_empty_targets() {
    let layout = Layout::row(Area::new(0.0, 0.0, TARGET_GAP, 50.0));
    for target in Target::ALL {
        assert_eq!(layout.area(target).size.width, 0.0);
    }
    assert_eq!(layout.at(Point::new(1.0, 1.0)), None);
}

#[test]
fn a_point_is_over_the_target_whose_rectangle_holds_it() {
    let layout = layout();
    for target in Target::ALL {
        assert_eq!(layout.at(inside(target)), Some(target));
    }
    // In the gap, and outside on every side.
    let gap = Point::new(120.0 + TARGET_GAP / 2.0, 50.0);
    assert_eq!(layout.at(gap), None);
    assert_eq!(layout.at(Point::new(19.9, 50.0)), None);
    assert_eq!(layout.at(Point::new(50.0, 9.9)), None);
    assert_eq!(layout.at(Point::new(50.0, 90.0)), None);
    assert_eq!(layout.at(Point::new(1_000.0, 50.0)), None);
}

#[test]
fn only_the_left_and_top_edges_belong_to_a_rectangle() {
    let area = Area::new(10.0, 20.0, 30.0, 40.0);
    assert!(area.contains(Point::new(10.0, 20.0)));
    assert!(area.contains(Point::new(39.9, 59.9)));
    assert!(!area.contains(Point::new(40.0, 30.0)));
    assert!(!area.contains(Point::new(20.0, 60.0)));
    assert!(!area.contains(Point::new(f32::NAN, 30.0)));
}

#[test]
fn rectangles_given_by_hand_are_used_as_they_are() {
    let layout = Layout::new(
        Area::new(0.0, 0.0, 10.0, 10.0),
        Area::new(0.0, 20.0, 10.0, 10.0),
        Area::new(0.0, 40.0, 10.0, 10.0),
    );
    assert_eq!(layout.at(Point::new(5.0, 5.0)), Some(Target::Keep));
    assert_eq!(layout.at(Point::new(5.0, 25.0)), Some(Target::Convert));
    assert_eq!(layout.at(Point::new(5.0, 45.0)), Some(Target::Phone));
    assert_eq!(layout.at(Point::new(5.0, 15.0)), None);
}

#[test]
fn overlapping_rectangles_go_to_the_first_target() {
    let whole = Area::new(0.0, 0.0, 10.0, 10.0);
    let layout = Layout::new(whole, whole, whole);
    assert_eq!(layout.at(Point::new(5.0, 5.0)), Some(Target::Keep));
}

#[test]
fn the_targets_show_only_while_files_are_dragged() {
    let mut zone = DropZone::default();
    assert!(!zone.shows_targets());
    assert!(zone.enter(&Offer::Files(files(&["a.png"]))));
    assert!(zone.shows_targets());
    assert!(zone.leave());
    assert!(!zone.shows_targets());
    // Leaving twice changes nothing the second time.
    assert!(!zone.leave());
}

#[test]
fn dragged_text_shows_no_targets_and_can_be_dropped_anywhere() {
    let mut zone = DropZone::default();
    assert!(!zone.enter(&Offer::Text));
    assert!(!zone.shows_targets());
    for point in [inside(Target::Keep), Point::new(-5.0, -5.0)] {
        let moved = zone.hover(&layout(), point);
        assert_eq!(
            moved,
            Moved {
                feedback: Feedback::Copy,
                redraw: false
            }
        );
    }
    for target in Target::ALL {
        assert_eq!(zone.look(target), Hover::Resting);
    }
}

#[test]
fn an_offer_without_files_is_no_drag() {
    let mut zone = DropZone::default();
    assert!(!zone.enter(&Offer::Files(Vec::new())));
    assert!(!zone.shows_targets());
    let moved = zone.hover(&layout(), inside(Target::Keep));
    assert_eq!(moved.feedback, Feedback::None);
}

#[test]
fn the_target_under_the_pointer_stands_out_and_the_others_step_aside() {
    let mut zone = dragging_files();
    for target in Target::ALL {
        assert_eq!(zone.look(target), Hover::Resting);
    }

    let moved = zone.hover(&layout(), inside(Target::Convert));
    assert!(moved.redraw);
    assert_eq!(zone.look(Target::Keep), Hover::Aside);
    assert_eq!(zone.look(Target::Convert), Hover::Over);
    assert_eq!(zone.look(Target::Phone), Hover::Aside);

    // Moving within the same target changes nothing to draw.
    let nearby = Point::new(inside(Target::Convert).x + 3.0, 20.0);
    assert!(!zone.hover(&layout(), nearby).redraw);

    let moved = zone.hover(&layout(), Point::new(0.0, 0.0));
    assert!(moved.redraw);
    for target in Target::ALL {
        assert_eq!(zone.look(target), Hover::Resting);
    }
}

#[test]
fn the_pointer_shows_what_a_drop_would_do() {
    let mut zone = dragging_files();
    let layout = layout();
    let feedback = |zone: &mut DropZone, point| zone.hover(&layout, point).feedback;
    assert_eq!(feedback(&mut zone, inside(Target::Keep)), Feedback::Link);
    assert_eq!(feedback(&mut zone, inside(Target::Convert)), Feedback::Copy);
    assert_eq!(feedback(&mut zone, inside(Target::Phone)), Feedback::Copy);
    assert_eq!(feedback(&mut zone, Point::new(0.0, 0.0)), Feedback::None);
}

#[test]
fn nothing_is_hovered_before_a_drag_entered() {
    let mut zone = DropZone::default();
    let moved = zone.hover(&layout(), inside(Target::Keep));
    assert_eq!(
        moved,
        Moved {
            feedback: Feedback::None,
            redraw: false
        }
    );
    assert_eq!(zone.look(Target::Keep), Hover::Resting);
}

#[test]
fn a_drop_on_each_target_asks_for_its_own_thing() {
    let dropped = files(&["a.png", "b.pdf"]);
    let cases = [
        (Target::Keep, Action::Keep(dropped.clone())),
        (Target::Convert, Action::Convert(dropped.clone())),
        (Target::Phone, Action::SendToPhone(dropped.clone())),
    ];
    for (target, expected) in cases {
        let mut zone = dragging_files();
        zone.hover(&layout(), inside(target));
        let action = zone.drop(&layout(), Payload::Files(dropped.clone()), inside(target));
        assert_eq!(action.as_ref(), Some(&expected));
        assert_eq!(action.unwrap().feedback(), target.feedback());
        // The drag is over: the targets go away.
        assert!(!zone.shows_targets());
        assert_eq!(zone.look(target), Hover::Resting);
    }
}

#[test]
fn the_place_of_the_drop_counts_not_the_last_hover() {
    let mut zone = dragging_files();
    zone.hover(&layout(), inside(Target::Keep));
    let payload = Payload::Files(files(&["a.png"]));
    let action = zone.drop(&layout(), payload, inside(Target::Phone));
    assert_eq!(action, Some(Action::SendToPhone(files(&["a.png"]))));
}

#[test]
fn a_drop_beside_the_targets_asks_for_nothing_and_ends_the_drag() {
    let mut zone = dragging_files();
    let payload = Payload::Files(files(&["a.png"]));
    assert_eq!(zone.drop(&layout(), payload, Point::new(0.0, 0.0)), None);
    assert!(!zone.shows_targets());

    let mut zone = dragging_files();
    let nothing = Payload::Files(Vec::new());
    assert_eq!(zone.drop(&layout(), nothing, inside(Target::Keep)), None);
}

#[test]
fn dropped_text_becomes_a_note_wherever_it_lands() {
    for point in [inside(Target::Convert), Point::new(0.0, 0.0)] {
        let mut zone = DropZone::default();
        zone.enter(&Offer::Text);
        let action = zone.drop(
            &layout(),
            Payload::Text("call the dentist".to_owned()),
            point,
        );
        assert_eq!(action, Some(Action::Note("call the dentist".to_owned())));
        assert_eq!(action.unwrap().feedback(), Feedback::Copy);
    }
    let mut zone = DropZone::default();
    zone.enter(&Offer::Text);
    let empty = Payload::Text(String::new());
    assert_eq!(zone.drop(&layout(), empty, Point::new(0.0, 0.0)), None);
}

#[test]
fn a_new_drag_starts_with_nothing_hovered() {
    let mut zone = dragging_files();
    zone.hover(&layout(), inside(Target::Keep));
    // A second drag enters before the first one was seen to leave. The
    // targets stay, but the one that stood out no longer does.
    assert!(zone.enter(&Offer::Files(files(&["b.png"]))));
    assert!(zone.shows_targets());
    assert_eq!(zone.look(Target::Keep), Hover::Resting);
    assert!(!zone.enter(&Offer::Files(files(&["c.png"]))));
}

#[test]
fn every_target_has_a_title_in_both_languages() {
    let mut titles = Vec::new();
    for target in Target::ALL {
        for lang in Lang::ALL {
            titles.push(target.title().get(lang));
        }
    }
    let count = titles.len();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), count);
}

#[test]
fn a_debug_print_of_an_action_holds_no_content() {
    let note = Action::Note("my secret".to_owned());
    assert_eq!(format!("{note:?}"), "Note(9 bytes)");
    let keep = Action::Keep(files(&["secret.txt"]));
    assert_eq!(format!("{keep:?}"), "Keep(1)");
}
