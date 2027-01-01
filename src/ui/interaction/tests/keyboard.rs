use super::*;

/// Presses Tab until the keyboard is back where it started, and returns
/// every stop on the way.
fn round(rig: &mut Rig, key: Key) -> Vec<Id> {
    let mut stops = Vec::new();
    for _ in 0..20 {
        assert_eq!(rig.key(key), Action::None);
        let focus = rig.focus().unwrap();
        if stops.first() == Some(&focus) {
            break;
        }
        stops.push(focus);
    }
    stops
}

#[test]
fn tab_visits_every_stop_in_order_and_goes_round() {
    let mut rig = Rig::new();
    let stops = round(&mut rig, Key::Tab);
    // The disabled button is skipped; tabs and list are one stop each.
    assert_eq!(stops, [SAVE, DELETE, VOLUME, tab(0), row(0), FIELD, HELP]);
    assert!(rig.input.pointing(SAVE).ring);
}

#[test]
fn shift_tab_goes_the_other_way() {
    let mut rig = Rig::new();
    let stops = round(&mut rig, Key::BackTab);
    assert_eq!(stops, [HELP, FIELD, row(0), tab(0), VOLUME, DELETE, SAVE]);
}

#[test]
fn tab_enters_a_row_of_tabs_at_the_selected_one() {
    let mut rig = Rig::new();
    rig.frame = page(50.0, 2);
    rig.click(VOLUME);
    rig.key(Key::Tab);
    assert_eq!(rig.focus(), Some(tab(2)));
    rig.key(Key::Tab);
    assert_eq!(rig.focus(), Some(row(0)));
    rig.key(Key::BackTab);
    assert_eq!(rig.focus(), Some(tab(2)));
}

#[test]
fn tab_leaves_a_list_from_any_row() {
    let mut rig = Rig::new();
    rig.click(row(2));
    rig.key(Key::Tab);
    assert_eq!(rig.focus(), Some(FIELD));
    rig.click(row(2));
    rig.key(Key::BackTab);
    assert_eq!(rig.focus(), Some(tab(0)));
}

#[test]
fn tab_on_an_empty_frame_goes_nowhere() {
    let mut input = Interaction::default();
    let frame = Frame::default();
    assert_eq!(
        input.handle(&frame, Event::KeyDown(Key::Tab), 0.0),
        Action::None
    );
    assert_eq!(input.focused(), None);
}

#[test]
fn the_ring_shows_after_the_keyboard_and_hides_after_the_pointer() {
    let mut rig = Rig::new();
    rig.key(Key::Tab);
    assert!(rig.input.pointing(SAVE).ring);
    rig.click(DELETE);
    assert!(!rig.input.pointing(DELETE).ring);
    rig.key(Key::Tab);
    assert!(rig.input.pointing(VOLUME).ring);
    rig.send(Event::Blur);
    assert!(!rig.input.pointing(VOLUME).ring);
    assert_eq!(rig.focus(), Some(VOLUME));
}

#[test]
fn enter_activates_at_once() {
    let mut rig = Rig::new();
    rig.key(Key::Tab);
    assert_eq!(rig.key(Key::Enter), Action::Activate(SAVE));
}

#[test]
fn space_activates_when_it_comes_up() {
    let mut rig = Rig::new();
    rig.key(Key::Tab);
    assert_eq!(rig.key(Key::Space), Action::None);
    assert!(rig.input.pointing(SAVE).pressed);
    assert_eq!(rig.send(Event::KeyUp(Key::Space)), Action::Activate(SAVE));
    assert!(!rig.input.pointing(SAVE).pressed);
}

#[test]
fn escape_calls_off_a_held_space_bar() {
    let mut rig = Rig::new();
    rig.key(Key::Tab);
    rig.key(Key::Space);
    assert_eq!(rig.key(Key::Escape), Action::None);
    assert_eq!(rig.send(Event::KeyUp(Key::Space)), Action::Unused);
}

#[test]
fn keys_without_a_use_are_handed_back() {
    let mut rig = Rig::new();
    // Nothing has the keyboard.
    for key in [Key::Enter, Key::Space, Key::Left, Key::Home, Key::Escape] {
        assert_eq!(rig.key(key), Action::Unused, "{key:?}");
    }
    assert_eq!(rig.send(Event::KeyUp(Key::Enter)), Action::Unused);
    // Home means nothing on a plain button.
    rig.key(Key::Tab);
    assert_eq!(rig.key(Key::Home), Action::Unused);
}

#[test]
fn a_text_field_keeps_its_keys_except_tab() {
    let mut rig = Rig::new();
    rig.click(FIELD);
    for key in [
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Home,
        Key::End,
        Key::Enter,
        Key::Space,
    ] {
        assert_eq!(rig.key(key), Action::Unused, "{key:?}");
        assert_eq!(rig.focus(), Some(FIELD));
    }
    assert_eq!(rig.key(Key::Tab), Action::None);
    assert_eq!(rig.focus(), Some(HELP));
}

#[test]
fn arrows_move_a_slider_by_a_twentieth_and_home_and_end_to_its_ends() {
    let mut rig = Rig::new();
    rig.click(DELETE);
    rig.key(Key::Tab);
    let adjust = |value: f32| Action::Adjust {
        id: VOLUME,
        value,
        done: true,
    };
    assert_eq!(rig.key(Key::Right), adjust(55.0));
    assert_eq!(rig.key(Key::Up), adjust(55.0));
    assert_eq!(rig.key(Key::Left), adjust(45.0));
    assert_eq!(rig.key(Key::Down), adjust(45.0));
    assert_eq!(rig.key(Key::Home), adjust(0.0));
    assert_eq!(rig.key(Key::End), adjust(100.0));
    assert_eq!(rig.key(Key::Enter), Action::Unused);
    // At its end it stays there.
    rig.frame = page(100.0, 0);
    assert_eq!(rig.key(Key::Right), adjust(100.0));
}

#[test]
fn arrows_move_through_tabs_and_select_as_they_go() {
    let mut rig = Rig::new();
    rig.click(VOLUME);
    rig.key(Key::Tab);
    assert_eq!(rig.key(Key::Right), Action::Activate(tab(1)));
    assert_eq!(rig.focus(), Some(tab(1)));
    assert!(rig.input.pointing(tab(1)).ring);
    assert_eq!(rig.key(Key::End), Action::Activate(tab(2)));
    // At the end the key is used up: it must not jump out of the row.
    assert_eq!(rig.key(Key::Right), Action::None);
    assert_eq!(rig.focus(), Some(tab(2)));
    assert_eq!(rig.key(Key::Home), Action::Activate(tab(0)));
    assert_eq!(rig.key(Key::Left), Action::None);
    assert_eq!(rig.key(Key::Enter), Action::Activate(tab(0)));
}

#[test]
fn arrows_move_through_a_list_without_choosing() {
    let mut rig = Rig::new();
    rig.click(row(0));
    assert_eq!(rig.key(Key::Down), Action::None);
    assert_eq!(rig.focus(), Some(row(1)));
    assert_eq!(rig.key(Key::End), Action::None);
    assert_eq!(rig.focus(), Some(row(2)));
    assert_eq!(rig.key(Key::Down), Action::None);
    assert_eq!(rig.focus(), Some(row(2)));
    assert_eq!(rig.key(Key::Up), Action::None);
    assert_eq!(rig.key(Key::Home), Action::None);
    assert_eq!(rig.focus(), Some(row(0)));
    assert_eq!(rig.key(Key::Enter), Action::Activate(row(0)));
}

#[test]
fn arrows_go_to_the_nearest_control_that_way() {
    let mut rig = Rig::new();
    rig.click(SAVE);
    assert_eq!(rig.key(Key::Right), Action::None);
    assert_eq!(rig.focus(), Some(DELETE));
    // The disabled button is passed over; the list is next to the right.
    rig.key(Key::Right);
    assert_eq!(rig.focus(), Some(row(0)));
    rig.key(Key::Left);
    assert_eq!(rig.focus(), Some(DELETE));
    rig.key(Key::Down);
    assert_eq!(rig.focus(), Some(VOLUME));
}

#[test]
fn an_arrow_with_nothing_that_way_is_handed_back() {
    let mut rig = Rig::new();
    rig.click(SAVE);
    assert_eq!(rig.key(Key::Left), Action::Unused);
    assert_eq!(rig.key(Key::Up), Action::Unused);
    assert_eq!(rig.focus(), Some(SAVE));
    // Sideways out of a list is the nearest control, not a row.
    rig.click(row(1));
    assert_eq!(rig.key(Key::Left), Action::None);
    assert_ne!(rig.focus(), Some(row(0)));
    assert_ne!(rig.focus(), Some(row(1)));
}

#[test]
fn the_keyboard_shows_a_tooltip_at_once() {
    let mut rig = Rig::new();
    rig.click(FIELD);
    rig.key(Key::Tab);
    assert_eq!(rig.focus(), Some(HELP));
    assert_eq!(rig.input.tooltip(&rig.frame, 0.0), Some(HELP));
    // A click gives the keyboard too, but then the pointer decides.
    rig.send(Event::Leave);
    rig.input.set_focus(Some(HELP), false);
    assert_eq!(rig.input.tooltip(&rig.frame, 0.0), None);
}

#[test]
fn the_keyboard_can_be_given_to_an_element() {
    let mut rig = Rig::new();
    rig.input.set_focus(Some(FIELD), true);
    assert!(rig.input.pointing(FIELD).ring);
    rig.input.set_focus(None, true);
    assert_eq!(rig.focus(), None);
    assert!(!rig.input.pointing(FIELD).focused);
}

#[test]
fn a_button_of_the_window_works_by_pointer_and_leaves_the_keyboard_alone() {
    let close = Id::new("close");
    let mut rig = Rig::new();
    rig.frame = Frame::default();
    for (id, left) in [(SAVE, 0.0), (DELETE, 70.0)] {
        let rect = Rect::new(left, 0.0, 60.0, 28.0);
        rig.frame.add(id, Role::Button, rect);
    }
    let rect = Rect::new(140.0, 0.0, 46.0, 32.0);
    rig.frame.add(close, Role::Button, rect).aside();
    rig.click(DELETE);
    assert_eq!(rig.click(close), Action::Activate(close));
    assert_eq!(rig.focus(), Some(DELETE));
    rig.key(Key::Right);
    assert_eq!(rig.focus(), Some(DELETE));
    rig.key(Key::Tab);
    assert_eq!(rig.focus(), Some(SAVE));
}
