use super::*;
use crate::accessibility::testing::{
    CLIPS, DELETE, FIELD, LIST, LOADED, MUTE, NOTES, ORIGIN, PIN, ROWS, SAVE, TABS, TITLE, TYPED,
    VOLUME, open, page, row, view,
};
use crate::accessibility::{Pattern, spare_name};

const ID: Id = Id::new("one");

fn square(x: f32) -> Rect {
    Rect::new(x, 0.0, 30.0, 30.0)
}

/// The keys of the nodes at `places`.
fn keys(tree: &Tree, places: &[usize]) -> Vec<Key> {
    let nodes = places.iter().filter_map(|&at| tree.get(at));
    nodes.map(|node| node.key).collect()
}

/// The node of an element that is alone on the panel.
fn alone(add: impl FnOnce(&mut Frame)) -> Node {
    let mut frame = Frame::default();
    add(&mut frame);
    open(&frame).nodes()[0].clone()
}

#[test]
fn a_hidden_panel_has_nothing_to_find() {
    let hidden = View {
        shown: Target::Hidden,
        ..view(Some(SAVE.id))
    };
    let tree = Tree::build(&page(), &hidden);
    assert!(tree == Tree::hidden());
    assert!(tree.nodes().is_empty() && tree.top().is_empty());
    assert_eq!((tree.name(), tree.focus()), ("", None));
    assert!(tree.rect().is_empty());
    assert_eq!(tree.at(ORIGIN.0 + 60, ORIGIN.1 + 300), None);
}

#[test]
fn the_small_notch_and_the_open_panel_each_have_their_own_name() {
    let mut names = Vec::new();
    for lang in [Lang::Nl, Lang::En] {
        for shown in [Target::Small, Target::Open] {
            let view = View {
                shown,
                lang,
                ..view(None)
            };
            let tree = Tree::build(&page(), &view);
            assert_eq!(tree.name(), root_name(shown, lang));
            assert_eq!(tree.shown(), shown);
            names.push(tree.name());
        }
    }
    assert_eq!(names[..2], ["Notch", "Notch-paneel"]);
    assert!(names.iter().all(|name| !name.is_empty()));
}

#[test]
fn the_panel_and_its_nodes_lie_where_they_are_on_the_screen() {
    let tree = open(&page());
    let place = |rect: PixelRect| (rect.left, rect.top, rect.width, rect.height);
    // The window starts at 100, 50 and shows 1.5 pixels for a DIP.
    assert_eq!(place(tree.rect()), (130, 50, 600, 450));
    let save = tree.node(SAVE).unwrap();
    assert_eq!(place(save.rect), (145, 320, 90, 42));
    assert!(
        tree.nodes()
            .iter()
            .all(|node| tree.rect().holds(&node.rect))
    );
}

#[test]
fn a_node_keeps_its_key_from_one_frame_to_the_next() {
    let (first, second) = (open(&page()), open(&page()));
    let all = |tree: &Tree| tree.nodes().iter().map(|node| node.key).collect::<Vec<_>>();
    assert_eq!(all(&first), all(&second));
    for node in first.nodes() {
        assert_eq!(first.node(node.key), Some(node));
    }
}

#[test]
fn elements_that_share_an_id_are_told_apart() {
    let mut frame = Frame::default();
    for x in [0.0, 40.0, 80.0] {
        frame.add(ID, Role::Button, square(x)).name("Weg");
    }
    let tree = open(&frame);
    let nth: Vec<u32> = tree.nodes().iter().map(|node| node.key.nth).collect();
    assert_eq!(nth, [0, 1, 2]);
    assert_eq!(tree.find(Key { id: ID, nth: 2 }), Some(2));
}

#[test]
fn a_node_is_called_by_all_the_words_it_shows() {
    let tree = open(&page());
    let words = |key| {
        let node = tree.node(key).unwrap();
        (node.name.as_str(), node.help.as_str())
    };
    assert_eq!(words(row(0)), ("Tandarts, Vandaag, 14:15", ""));
    assert_eq!(words(SAVE), ("Opslaan", "Bewaart de notitie"));
    // An icon is called by its tooltip, which is then not said twice.
    assert_eq!(words(PIN), ("Vastzetten", ""));
}

#[test]
fn words_that_say_the_same_twice_are_no_help() {
    let node = alone(|frame| {
        frame
            .add(ID, Role::Button, square(0.0))
            .name(" Opslaan ")
            .detail("Opslaan");
    });
    assert_eq!((node.name.as_str(), node.help.as_str()), ("Opslaan", ""));
}

#[test]
fn nothing_the_keyboard_reaches_is_without_a_name() {
    let roles = [
        Role::Button,
        Role::Switch,
        Role::Slider,
        Role::Tab,
        Role::ListItem,
        Role::TextField,
    ];
    for lang in [Lang::Nl, Lang::En] {
        for role in roles {
            let mut frame = Frame::default();
            frame.add(ID, role, square(0.0)).name("  ");
            let tree = Tree::build(&frame, &View { lang, ..view(None) });
            let node = &tree.nodes()[0];
            assert!(node.focusable);
            let spare = spare_name(role).unwrap().get(lang);
            assert_eq!(node.name, spare, "{role:?}");
            assert!(!node.name.is_empty());
        }
    }
}

#[test]
fn what_only_decorates_and_tooltips_are_left_out() {
    let tree = open(&page());
    assert!(tree.node(Key::of(Id::new("mark"))).is_none());
    assert!(tree.node(Key::of(Id::new("tip"))).is_none());
    let mut frame = Frame::default();
    for (at, role) in [Role::Text, Role::Header, Role::Image, Role::Status]
        .into_iter()
        .enumerate()
    {
        frame.add(ID.item(at as u64), role, square(0.0)).name(" ");
        frame
            .add(ID.item(9 + at as u64), role, square(0.0))
            .name("Leeg");
    }
    let tree = open(&frame);
    assert_eq!(tree.nodes().len(), 4);
    assert!(tree.nodes().iter().all(|node| node.name == "Leeg"));
}

#[test]
fn nodes_lie_in_what_they_are_part_of() {
    let tree = open(&page());
    let top = [
        TITLE, TABS, LIST, SAVE, PIN, DELETE, MUTE, VOLUME, LOADED, FIELD,
    ];
    assert_eq!(keys(&tree, tree.top()), top);
    let tabs = tree.node(TABS).unwrap();
    assert_eq!(keys(&tree, &tabs.children), [NOTES, CLIPS]);
    let list = tree.node(LIST).unwrap();
    assert_eq!(keys(&tree, &list.children), [row(0), row(1), row(2)]);
    for (at, node) in tree.nodes().iter().enumerate() {
        for &child in &node.children {
            assert_eq!(tree.get(child).unwrap().parent, Some(at));
        }
        assert!(tree.siblings(at).contains(&at));
    }
}

#[test]
fn neighbours_go_both_ways_and_stop_at_the_ends() {
    let tree = open(&page());
    let next = |key, after| {
        let at = tree.neighbour(tree.find(key).unwrap(), after)?;
        tree.get(at).map(|node| node.key)
    };
    assert_eq!(next(NOTES, true), Some(CLIPS));
    assert_eq!(next(CLIPS, false), Some(NOTES));
    assert_eq!(next(NOTES, false), None);
    assert_eq!(next(CLIPS, true), None);
    assert_eq!(next(TITLE, true), Some(TABS));
    assert_eq!(next(FIELD, true), None);
    assert_eq!(tree.neighbour(tree.nodes().len(), true), None);
}

#[test]
fn a_part_of_something_that_was_not_drawn_lies_on_the_panel() {
    let mut frame = Frame::default();
    frame.open(Id::new("nowhere"));
    frame.add(ID, Role::Button, square(0.0)).name("Los");
    let tree = open(&frame);
    assert_eq!(tree.top(), [0]);
    assert_eq!(tree.nodes()[0].parent, None);
}

#[test]
fn a_scroll_area_is_a_list_when_it_holds_rows() {
    let tree = open(&page());
    let list = tree.node(LIST).unwrap();
    assert_eq!(list.control, Control::List);
    assert!(list.patterns.has(Pattern::Selection));
    let mut frame = Frame::default();
    frame.add(ID, Role::ScrollArea, square(0.0)).name("Tekst");
    frame.open(ID);
    frame.add(ID.child("group"), Role::Group, square(0.0));
    frame.open(ID.child("group"));
    frame.add(SAVE.id, Role::Button, square(0.0)).name("Verder");
    let tree = open(&frame);
    let area = &tree.nodes()[0];
    assert_eq!(area.control, Control::Pane);
    assert!(!area.patterns.has(Pattern::Selection));
    // What lies deeper in the area can be scrolled to as well.
    let button = tree.node(SAVE).unwrap();
    assert!(button.patterns.has(Pattern::ScrollItem));
    assert!(button.patterns.has(Pattern::Invoke));
}

#[test]
fn a_row_below_the_edge_is_there_but_not_on_the_screen() {
    let tree = open(&page());
    let below = tree.node(row(2)).unwrap();
    assert!(below.offscreen && below.rect.is_empty());
    assert!(below.focusable);
    assert!(!tree.node(row(1)).unwrap().offscreen);
}

#[test]
fn the_place_in_a_set_counts_from_one() {
    let tree = open(&page());
    assert_eq!(tree.node(row(1)).unwrap().place, Some((2, ROWS as u32)));
    assert_eq!(tree.node(SAVE).unwrap().place, None);
}

#[test]
fn a_node_holds_what_its_element_holds() {
    let tree = open(&page());
    let held = |key| tree.node(key).unwrap().held.clone();
    assert_eq!(held(MUTE), Held::Toggle(true));
    assert_eq!(held(PIN), Held::Toggle(false));
    assert_eq!(held(SAVE), Held::Nothing);
    assert_eq!(held(FIELD), Held::Text(TYPED.to_owned()));
    let volume = Held::Range {
        now: 40.0,
        min: 0.0,
        max: 100.0,
        step: 5.0,
    };
    assert_eq!(held(VOLUME), volume);
    assert!(tree.node(row(1)).unwrap().selected);
    assert!(!tree.node(DELETE).unwrap().enabled);
}

#[test]
fn only_a_switch_is_called_something_of_its_own() {
    let tree = open(&page());
    for node in tree.nodes() {
        let kind = if node.key == MUTE { "schakelaar" } else { "" };
        assert_eq!(node.kind, kind, "{:?}", node.role);
    }
}

#[test]
fn what_can_be_set_is_not_read_only() {
    let tree = open(&page());
    let settable = tree.nodes().iter().filter(|node| !node.is_read_only());
    let settable: Vec<Key> = settable.map(|node| node.key).collect();
    assert_eq!(settable, [VOLUME, FIELD]);
}

#[test]
fn a_range_that_makes_no_sense_is_not_passed_on() {
    let held = |now, min, max, step| {
        let value = Value::Range {
            now,
            min,
            max,
            step,
        };
        let node = alone(|frame| {
            frame.add(ID, Role::Progress, square(0.0)).value(value);
        });
        (node.held, node.patterns.has(Pattern::RangeValue))
    };
    let none = (Held::Nothing, false);
    assert_eq!(held(f32::NAN, 0.0, 1.0, 0.0), none);
    assert_eq!(held(0.5, 0.0, f32::INFINITY, 0.0), none);
    assert_eq!(held(0.5, 1.0, 0.0, 0.0), none);
    let full = Held::Range {
        now: 1.0,
        min: 0.0,
        max: 1.0,
        step: 0.0,
    };
    assert_eq!(held(3.0, 0.0, 1.0, f32::NAN), (full, true));
}

#[test]
fn how_far_an_area_scrolled_is_not_its_value() {
    let node = alone(|frame| {
        frame
            .add(ID, Role::ScrollArea, square(0.0))
            .value(Value::Range {
                now: 10.0,
                min: 0.0,
                max: 90.0,
                step: 0.0,
            });
    });
    assert_eq!(node.held, Held::Nothing);
}

#[test]
fn a_field_whose_page_does_not_answer_is_empty() {
    let silent = |_: Id| None;
    let view = View {
        text: &silent,
        ..view(None)
    };
    let tree = Tree::build(&page(), &view);
    let field = tree.node(FIELD).unwrap();
    assert_eq!(field.held, Held::Text(String::new()));
}

#[test]
fn the_keyboard_is_on_what_can_be_used() {
    let focus = |id| {
        let tree = Tree::build(&page(), &view(Some(id)));
        let focused = tree.nodes().iter().filter(|node| node.focused);
        let focused: Vec<Key> = focused.map(|node| node.key).collect();
        let place = tree.focus().and_then(|at| tree.get(at));
        assert_eq!(place.map(|node| node.key), focused.first().copied());
        focused
    };
    assert_eq!(focus(SAVE.id), [SAVE]);
    assert_eq!(focus(row(1).id), [row(1)]);
    assert_eq!(focus(DELETE.id), []);
    assert_eq!(focus(TITLE.id), []);
    assert_eq!(focus(Id::new("nowhere")), []);
}

#[test]
fn the_topmost_node_is_at_a_pixel() {
    let tree = open(&page());
    let at = |x, y| {
        let node = tree.at(x, y).and_then(|at| tree.get(at));
        node.map(|node| node.key)
    };
    assert_eq!(at(150, 325), Some(SAVE));
    // The row lies on the list, the list on the panel.
    assert_eq!(at(150, 180), Some(row(0)));
    assert_eq!(at(135, 60), None);
    // The third row is cut off: its place is not on the screen.
    assert_eq!(at(150, 295), None);
}

#[test]
fn the_latest_news_is_a_node_without_a_place() {
    let tree = open(&page()).with_news("Gekopieerd");
    let news = tree.node(Tree::NEWS).unwrap();
    assert_eq!(news.name, "Gekopieerd");
    assert!(news.live && news.enabled && !news.focusable);
    assert!(news.rect.is_empty());
    let last = *tree.top().last().unwrap();
    assert_eq!(tree.find(Tree::NEWS), Some(last));
    // It is there once, and not on a panel nobody can see.
    assert_eq!(tree.clone().with_news("Weer").nodes().len(), last + 1);
    assert!(Tree::hidden().with_news("Gekopieerd").nodes().is_empty());
}

#[test]
fn a_tree_does_not_print_what_is_on_the_panel() {
    let printed = format!("{:?}", open(&page()));
    assert!(!printed.contains("Tandarts") && !printed.contains(TYPED));
}
