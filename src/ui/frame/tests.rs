use super::*;

const A: Id = Id::new("a");
const B: Id = Id::new("b");
const LIST: Id = Id::new("list");

fn square(x: f32) -> Rect {
    Rect::new(x, 0.0, 10.0, 10.0)
}

#[test]
fn an_element_keeps_what_it_was_given() {
    let mut frame = Frame::default();
    frame
        .add(A, Role::Slider, square(0.0))
        .name("Volume")
        .detail("Volume van het systeem")
        .value(Value::Toggle(true))
        .selected(true)
        .disabled(true)
        .position(2, 5);
    frame.add(B, Role::Button, square(20.0)).name("Opslaan");
    let a = *frame.get(A).unwrap();
    assert_eq!(frame.name(&a), "Volume");
    assert_eq!(frame.detail(&a), "Volume van het systeem");
    assert_eq!(a.value, Value::Toggle(true));
    assert!(a.selected && a.disabled);
    assert_eq!(a.position, Some((2, 5)));
    let b = *frame.get(B).unwrap();
    assert_eq!((frame.name(&b), frame.detail(&b)), ("Opslaan", ""));
    assert_eq!((b.value, b.position, b.parent), (Value::None, None, None));
    assert!(!b.selected && !b.disabled);
}

#[test]
fn the_other_words_of_an_element_are_told_as_one() {
    let mut frame = Frame::default();
    let place = square(0.0);
    frame
        .add(A, Role::ListItem, place)
        .name("Tandarts")
        .also(&["Controle", "", "14:15"])
        .detail("Opent de afspraak");
    frame
        .add(B, Role::ListItem, place)
        .name("Lunch")
        .also(&["", ""]);
    let told = |id| frame.get(id).map(|element| frame.also(element));
    assert_eq!(told(A), Some("Controle, 14:15"));
    assert_eq!(told(B), Some(""));
    let a = frame.get(A).unwrap();
    assert_eq!(frame.name(a), "Tandarts");
    assert_eq!(frame.detail(a), "Opent de afspraak");
}

#[test]
fn the_topmost_usable_element_takes_the_pointer() {
    let mut frame = Frame::default();
    frame.add(A, Role::ListItem, Rect::new(0.0, 0.0, 100.0, 20.0));
    frame.add(
        Id::new("label"),
        Role::Text,
        Rect::new(0.0, 0.0, 50.0, 20.0),
    );
    frame.add(B, Role::Button, Rect::new(80.0, 0.0, 20.0, 20.0));
    // Text lies on the row but does not take the pointer.
    assert_eq!(frame.hit(Point::new(10.0, 10.0)).unwrap().id, A);
    // The button was drawn later, so it lies on top.
    assert_eq!(frame.hit(Point::new(90.0, 10.0)).unwrap().id, B);
    assert!(frame.hit(Point::new(10.0, 30.0)).is_none());
}

#[test]
fn a_disabled_control_still_takes_the_pointer_but_cannot_be_used() {
    let mut frame = Frame::default();
    frame.add(A, Role::ListItem, Rect::new(0.0, 0.0, 100.0, 20.0));
    frame
        .add(B, Role::Button, Rect::new(80.0, 0.0, 20.0, 20.0))
        .disabled(true);
    let hit = frame.hit(Point::new(90.0, 10.0)).unwrap();
    assert_eq!(hit.id, B);
    assert!(!hit.is_usable());
    assert!(frame.get(A).unwrap().is_usable());
}

#[test]
fn children_know_their_parent_and_are_cut_off_with_it() {
    let mut frame = Frame::default();
    let viewport = Rect::new(0.0, 0.0, 100.0, 30.0);
    frame.add(LIST, Role::ScrollArea, viewport);
    frame.open(LIST);
    frame.clip(viewport);
    frame.add(A, Role::ListItem, Rect::new(0.0, 20.0, 100.0, 20.0));
    frame.add(B, Role::ListItem, Rect::new(0.0, 40.0, 100.0, 20.0));
    frame.unclip();
    frame.close();
    frame.add(Id::new("after"), Role::Button, square(200.0));
    let a = frame.get(A).unwrap();
    assert_eq!(a.parent, Some(LIST));
    assert_eq!(a.visible, Rect::new(0.0, 20.0, 100.0, 10.0));
    // Half of the first row shows; the second one not at all.
    assert_eq!(frame.hit(Point::new(5.0, 25.0)).unwrap().id, A);
    assert!(frame.hit(Point::new(5.0, 35.0)).is_none());
    assert!(frame.get(B).unwrap().visible.is_empty());
    assert!(frame.hit(Point::new(5.0, 45.0)).is_none());
    let children: Vec<Id> = frame.children(LIST).map(|child| child.id).collect();
    assert_eq!(children, [A, B]);
    assert_eq!(frame.get(Id::new("after")).unwrap().parent, None);
    assert_eq!(frame.scroll_area_at(Point::new(5.0, 5.0)).unwrap().id, LIST);
    assert!(frame.scroll_area_at(Point::new(5.0, 50.0)).is_none());
}

#[test]
fn a_cut_inside_a_cut_keeps_both() {
    let mut frame = Frame::default();
    frame.clip(Rect::new(0.0, 0.0, 50.0, 50.0));
    frame.clip(Rect::new(40.0, 40.0, 50.0, 50.0));
    frame.add(A, Role::Button, Rect::new(0.0, 0.0, 100.0, 100.0));
    frame.unclip();
    frame.add(B, Role::Button, Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!(
        frame.get(A).unwrap().visible,
        Rect::new(40.0, 40.0, 10.0, 10.0)
    );
    assert_eq!(
        frame.get(B).unwrap().visible,
        Rect::new(0.0, 0.0, 50.0, 50.0)
    );
}

#[test]
fn clearing_empties_the_frame() {
    let mut frame = Frame::default();
    frame.open(LIST);
    frame.clip(square(0.0));
    frame.add(A, Role::Button, square(0.0)).name("x");
    frame.clear();
    assert!(frame.elements().is_empty());
    frame.add(B, Role::Button, square(50.0)).name("y");
    let b = *frame.get(B).unwrap();
    assert_eq!(frame.name(&b), "y");
    assert_eq!((b.parent, b.visible), (None, square(50.0)));
}

#[test]
fn names_stay_out_of_debug_output() {
    let mut frame = Frame::default();
    frame.add(A, Role::Text, square(0.0)).name("geheim");
    assert!(!format!("{frame:?}").contains("geheim"));
}

#[test]
fn only_controls_are_interactive() {
    for role in [Role::Text, Role::Header, Role::Progress, Role::ScrollArea] {
        assert!(!role.is_interactive(), "{role:?}");
    }
    for role in [Role::Button, Role::Switch, Role::Slider, Role::TextField] {
        assert!(role.is_interactive(), "{role:?}");
    }
    assert!(Role::TabList.is_roving() && Role::List.is_roving());
    assert!(!Role::ScrollArea.is_roving());
}
