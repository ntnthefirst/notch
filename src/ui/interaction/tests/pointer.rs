use super::*;
use crate::theme::kit::CLICK_SLOP;

const NOWHERE: Point = Point::new(190.0, 100.0);

#[test]
fn the_element_under_the_pointer_is_hovered() {
    let mut rig = Rig::new();
    assert_eq!(rig.input.hovered(), None);
    rig.move_to(SAVE);
    assert_eq!(rig.input.hovered(), Some(SAVE));
    assert!(rig.input.pointing(SAVE).hovered);
    assert!(!rig.input.pointing(DELETE).hovered);
    rig.move_to(DELETE);
    assert_eq!(rig.input.hovered(), Some(DELETE));
    rig.send(Event::Move(NOWHERE));
    assert_eq!(rig.input.hovered(), None);
    rig.move_to(SAVE);
    rig.send(Event::Leave);
    assert_eq!(rig.input.hovered(), None);
}

#[test]
fn a_click_is_a_press_and_a_release_on_the_same_element() {
    let mut rig = Rig::new();
    assert_eq!(rig.press(SAVE), Action::None);
    assert!(rig.input.pointing(SAVE).pressed);
    assert_eq!(rig.input.pressed(), Some(SAVE));
    assert_eq!(rig.release(SAVE), Action::Activate(SAVE));
    assert!(!rig.input.pointing(SAVE).pressed);
    assert_eq!(rig.input.pressed(), None);
}

#[test]
fn a_button_dragged_off_comes_up_and_is_not_clicked() {
    let mut rig = Rig::new();
    rig.press(SAVE);
    rig.move_to(DELETE);
    // Still held, but not shown as pressed, and nothing else reacts.
    assert_eq!(rig.input.pressed(), Some(SAVE));
    assert!(!rig.input.pointing(SAVE).pressed);
    assert!(!rig.input.pointing(DELETE).hovered);
    // Back on it, it goes down again.
    rig.move_to(SAVE);
    assert!(rig.input.pointing(SAVE).pressed);
    rig.move_to(DELETE);
    assert_eq!(rig.release(DELETE), Action::None);
    // Let go on the other button: that one is now simply hovered.
    assert_eq!(rig.input.hovered(), Some(DELETE));
    assert!(rig.input.pointing(DELETE).hovered);
}

#[test]
fn a_release_without_a_press_does_nothing() {
    let mut rig = Rig::new();
    assert_eq!(rig.release(SAVE), Action::None);
}

#[test]
fn a_disabled_control_cannot_be_pressed() {
    let mut rig = Rig::new();
    assert_eq!(rig.click(LOCKED), Action::None);
    assert_eq!(rig.input.pressed(), None);
    assert_eq!(rig.focus(), None);
}

#[test]
fn a_click_gives_the_keyboard_without_showing_the_ring() {
    let mut rig = Rig::new();
    rig.click(DELETE);
    assert_eq!(rig.focus(), Some(DELETE));
    let pointing = rig.input.pointing(DELETE);
    assert!(pointing.focused && !pointing.ring);
}

#[test]
fn a_click_beside_every_control_takes_the_keyboard_away() {
    let mut rig = Rig::new();
    rig.click(FIELD);
    assert_eq!(rig.focus(), Some(FIELD));
    // What such a press means besides that is for the window to say.
    assert_eq!(rig.send(Event::Down(NOWHERE)), Action::Unused);
    assert_eq!(rig.focus(), None);
    // A click on a disabled control leaves it where it was.
    rig.click(FIELD);
    rig.click(LOCKED);
    assert_eq!(rig.focus(), Some(FIELD));
}

#[test]
fn a_slider_follows_the_pointer_from_press_to_release() {
    let mut rig = Rig::new();
    let adjust = |value: f32, done: bool| Action::Adjust {
        id: VOLUME,
        value,
        done,
    };
    assert_eq!(
        rig.send(Event::Down(Point::new(33.0, 50.0))),
        adjust(25.0, false)
    );
    assert_eq!(
        rig.send(Event::Move(Point::new(58.0, 50.0))),
        adjust(50.0, false)
    );
    // Far outside the slider it still follows, and stops at its ends.
    assert_eq!(
        rig.send(Event::Move(Point::new(500.0, 300.0))),
        adjust(100.0, false)
    );
    assert!(rig.input.pointing(VOLUME).pressed);
    assert_eq!(
        rig.send(Event::Move(Point::new(-40.0, 0.0))),
        adjust(0.0, false)
    );
    assert_eq!(
        rig.send(Event::Up(Point::new(83.0, 50.0))),
        adjust(75.0, true)
    );
    assert_eq!(rig.input.pressed(), None);
}

#[test]
fn escape_puts_a_dragged_slider_back() {
    let mut rig = Rig::new();
    rig.send(Event::Down(Point::new(100.0, 50.0)));
    rig.send(Event::Move(Point::new(20.0, 50.0)));
    assert_eq!(
        rig.key(Key::Escape),
        Action::Adjust {
            id: VOLUME,
            value: 50.0,
            done: true
        }
    );
    assert_eq!(rig.input.pressed(), None);
    // The release that follows means nothing any more.
    assert_eq!(rig.send(Event::Up(Point::new(20.0, 50.0))), Action::None);
}

#[test]
fn losing_the_keyboard_ends_a_drag_the_same_way() {
    let mut rig = Rig::new();
    rig.send(Event::Down(Point::new(100.0, 50.0)));
    assert_eq!(
        rig.send(Event::Blur),
        Action::Adjust {
            id: VOLUME,
            value: 50.0,
            done: true
        }
    );
}

#[test]
fn a_slider_with_steps_lands_on_them() {
    let mut frame = Frame::default();
    frame
        .add(VOLUME, Role::Slider, Rect::new(0.0, 0.0, 116.0, 20.0))
        .value(Value::Range {
            now: 0.0,
            min: 0.0,
            max: 10.0,
            step: 2.0,
        });
    let mut input = Interaction::default();
    let value_at = |input: &mut Interaction, x: f32| match input.handle(
        &frame,
        Event::Down(Point::new(x, 10.0)),
        0.0,
    ) {
        Action::Adjust { value, .. } => value,
        other => panic!("{other:?}"),
    };
    assert_eq!(value_at(&mut input, 8.0), 0.0);
    assert_eq!(value_at(&mut input, 36.0), 2.0);
    assert_eq!(value_at(&mut input, 41.0), 4.0);
    assert_eq!(value_at(&mut input, 115.0), 10.0);
}

#[test]
fn a_text_field_is_told_where_the_pointer_is_while_it_is_held() {
    let mut rig = Rig::new();
    let point = |x: f32, phase: Phase| Action::Point {
        id: FIELD,
        pointed: Pointed {
            at: Point::new(x, 120.0),
            phase,
            clicks: 1,
        },
    };
    assert_eq!(
        rig.send(Event::Down(Point::new(10.0, 120.0))),
        point(10.0, Phase::Down)
    );
    assert_eq!(rig.focus(), Some(FIELD));
    assert_eq!(
        rig.send(Event::Move(Point::new(60.0, 120.0))),
        point(60.0, Phase::Drag)
    );
    // Selecting goes on past the end of the field.
    assert_eq!(
        rig.send(Event::Move(Point::new(400.0, 120.0))),
        point(400.0, Phase::Drag)
    );
    assert_eq!(
        rig.send(Event::Up(Point::new(400.0, 120.0))),
        point(400.0, Phase::Up)
    );
    // Moving without holding is only a hover.
    assert_eq!(rig.send(Event::Move(Point::new(20.0, 120.0))), Action::None);
}

/// The count of the press that a text field is told about when the main
/// button goes down at `x` at the time `now`.
fn clicks_at(rig: &mut Rig, x: f32, now: f64) -> u8 {
    rig.now = now;
    let at = Point::new(x, 120.0);
    let down = rig.send(Event::Down(at));
    let up = rig.send(Event::Up(at));
    match (down, up) {
        (Action::Point { pointed: down, .. }, Action::Point { pointed: up, .. }) => {
            assert_eq!(down.clicks, up.clicks);
            down.clicks
        }
        other => panic!("not on the field: {other:?}"),
    }
}

#[test]
fn presses_that_follow_each_other_on_one_spot_are_counted() {
    let mut rig = Rig::new();
    assert_eq!(clicks_at(&mut rig, 10.0, 1.0), 1);
    assert_eq!(clicks_at(&mut rig, 11.0, 1.2), 2);
    assert_eq!(clicks_at(&mut rig, 10.0, 1.4), 3);
    // After the third the count starts over.
    assert_eq!(clicks_at(&mut rig, 10.0, 1.6), 1);
    assert_eq!(clicks_at(&mut rig, 10.0, 1.8), 2);
}

#[test]
fn a_press_that_comes_late_or_elsewhere_counts_as_the_first() {
    let mut rig = Rig::new();
    assert_eq!(clicks_at(&mut rig, 10.0, 1.0), 1);
    let late = 1.0 + f64::from(DOUBLE_CLICK) + 0.1;
    assert_eq!(clicks_at(&mut rig, 10.0, late), 1);
    assert_eq!(clicks_at(&mut rig, 10.0 + CLICK_SLOP + 1.0, late + 0.1), 1);
    // A press on something else in between breaks the row.
    assert_eq!(clicks_at(&mut rig, 10.0, 5.0), 1);
    rig.now = 5.1;
    rig.click(SAVE);
    assert_eq!(clicks_at(&mut rig, 10.0, 5.2), 1);
}

#[test]
fn the_time_of_a_double_click_follows_what_windows_says() {
    let mut rig = Rig::new();
    rig.input.set_double_click(0.2);
    assert_eq!(clicks_at(&mut rig, 10.0, 1.0), 1);
    assert_eq!(clicks_at(&mut rig, 10.0, 1.3), 1);
    assert_eq!(clicks_at(&mut rig, 10.0, 1.4), 2);
    // Hiding the panel forgets the presses, not the setting.
    rig.input.reset();
    assert_eq!(clicks_at(&mut rig, 10.0, 1.5), 1);
    assert_eq!(clicks_at(&mut rig, 10.0, 1.8), 1);
}

#[test]
fn a_new_frame_lets_go_of_what_is_gone() {
    let mut rig = Rig::new();
    rig.click(SAVE);
    rig.press(SAVE);
    let mut without = Frame::default();
    without.add(DELETE, Role::Button, Rect::new(0.0, 0.0, 60.0, 28.0));
    rig.input.reconcile(&without, 1.0);
    assert_eq!(rig.input.pressed(), None);
    assert_eq!(rig.focus(), None);
    // The pointer did not move, but another button is under it now.
    assert_eq!(rig.input.hovered(), Some(DELETE));
}

#[test]
fn a_new_frame_keeps_what_is_still_there() {
    let mut rig = Rig::new();
    rig.click(SAVE);
    rig.press(DELETE);
    let same = page(50.0, 0);
    rig.input.reconcile(&same, 1.0);
    assert_eq!(rig.input.pressed(), Some(DELETE));
    assert_eq!(rig.focus(), Some(DELETE));
}

#[test]
fn a_control_that_became_disabled_loses_press_and_keyboard() {
    let mut rig = Rig::new();
    rig.press(SAVE);
    let mut frame = Frame::default();
    frame
        .add(SAVE, Role::Button, Rect::new(0.0, 0.0, 60.0, 28.0))
        .disabled(true);
    rig.input.reconcile(&frame, 1.0);
    assert_eq!((rig.input.pressed(), rig.focus()), (None, None));
    assert_eq!(
        rig.input
            .handle(&frame, Event::Up(Point::new(5.0, 5.0)), 1.0),
        Action::None
    );
}

#[test]
fn a_tooltip_shows_once_the_pointer_has_rested() {
    let mut rig = Rig::new();
    rig.now = 10.0;
    rig.move_to(HELP);
    assert_eq!(rig.input.tooltip(&rig.frame, 10.0), None);
    assert_eq!(
        rig.input.wake_at(&rig.frame, 10.0),
        Some(10.0 + f64::from(TOOLTIP_DELAY))
    );
    assert_eq!(rig.input.tooltip(&rig.frame, 10.5), None);
    assert_eq!(rig.input.tooltip(&rig.frame, 10.7), Some(HELP));
    // Once it shows there is nothing left to wait for.
    assert_eq!(rig.input.wake_at(&rig.frame, 10.7), None);
    // Moving on the same element does not start the wait again.
    rig.now = 10.4;
    rig.send(Event::Move(Point::new(150.0, 115.0)));
    assert_eq!(rig.input.tooltip(&rig.frame, 10.7), Some(HELP));
}

#[test]
fn a_tooltip_goes_when_the_element_is_pressed_or_left() {
    let mut rig = Rig::new();
    rig.move_to(HELP);
    assert_eq!(rig.input.tooltip(&rig.frame, 5.0), Some(HELP));
    rig.press(HELP);
    assert_eq!(rig.input.tooltip(&rig.frame, 5.0), None);
    assert_eq!(rig.input.wake_at(&rig.frame, 0.1), None);
    rig.release(HELP);
    rig.move_to(SAVE);
    assert_eq!(rig.input.tooltip(&rig.frame, 50.0), None);
    // Nothing to explain, so nothing to wait for either.
    assert_eq!(rig.input.wake_at(&rig.frame, 0.0), None);
}

#[test]
fn hiding_the_panel_forgets_everything() {
    let mut rig = Rig::new();
    rig.click(SAVE);
    rig.press(DELETE);
    rig.input.reset();
    assert_eq!(
        (rig.input.hovered(), rig.input.pressed(), rig.focus()),
        (None, None, None)
    );
}

#[cfg(feature = "dev")]
#[test]
fn a_posed_element_shows_its_pose_whatever_the_pointer_does() {
    let mut rig = Rig::new();
    let pose = Pointing {
        hovered: true,
        pressed: true,
        ..Pointing::default()
    };
    rig.input.pose(SAVE, pose);
    rig.move_to(DELETE);
    assert_eq!(rig.input.pointing(SAVE), pose);
    assert!(rig.input.pointing(DELETE).hovered);
}
