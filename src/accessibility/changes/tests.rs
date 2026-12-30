use super::*;
use crate::accessibility::testing::{
    CLIPS, LIST, MUTE, NOTES, ORIGIN, PANEL, SAVE, open, page, row, view,
};
use crate::geometry::Rect;
use crate::testing::Dice;
use crate::ui::{Frame, Id, Role, Value};

const HERE: Rect = Rect::new(30.0, 30.0, 40.0, 40.0);

fn list(name: &str) -> Id {
    Id::new("lists").child(name)
}

/// Lists, each with its own name and rows of a number and a title.
fn lists(lists: &[(&str, &[(u64, &str)])]) -> Tree {
    lists_with(lists, None)
}

fn lists_with(lists: &[(&str, &[(u64, &str)])], focus: Option<Id>) -> Tree {
    let mut frame = Frame::default();
    for (name, rows) in lists {
        frame.add(list(name), Role::List, HERE).name(name);
        frame.open(list(name));
        for (number, title) in *rows {
            let id = list(name).item(*number);
            frame.add(id, Role::ListItem, HERE).name(title);
        }
        frame.close();
    }
    Tree::build(&frame, &view(focus))
}

const fn structure(id: Id) -> Change {
    Change::Structure(Some(Key::of(id)))
}

#[test]
fn a_frame_like_the_one_before_is_no_news() {
    assert_eq!(changes(&open(&page()), &open(&page())), []);
}

#[test]
fn a_panel_that_only_moved_is_no_news() {
    let moved = Tree::build(
        &page(),
        &crate::accessibility::View {
            origin: (ORIGIN.0 + 7, ORIGIN.1),
            panel: Rect::new(0.0, 0.0, PANEL.width(), PANEL.height()),
            ..view(None)
        },
    );
    assert_eq!(changes(&open(&page()), &moved), []);
}

#[test]
fn a_row_that_comes_goes_or_moves_is_told_of_its_list() {
    let old = lists(&[("a", &[(1, "Een"), (2, "Twee")]), ("b", &[(1, "Los")])]);
    let told = [structure(list("a"))];
    for rows in [
        &[(1, "Een"), (2, "Twee"), (3, "Drie")][..],
        &[(1, "Een")][..],
        &[(2, "Twee"), (1, "Een")][..],
        &[][..],
    ] {
        let new = lists(&[("a", rows), ("b", &[(1, "Los")])]);
        assert_eq!(changes(&old, &new), told, "{} rows", rows.len());
    }
}

#[test]
fn a_new_list_is_told_once_whatever_is_in_it() {
    let old = lists(&[("a", &[(1, "Een")])]);
    let new = lists(&[("a", &[(1, "Anders")]), ("b", &[(1, "Een"), (2, "Twee")])]);
    assert_eq!(changes(&old, &new), [Change::Structure(None)]);
}

#[test]
fn a_long_list_with_other_rows_is_one_event() {
    let titles: Vec<String> = (0..500).map(|row| format!("Rij {row}")).collect();
    let numbered = |offset: u64| -> Vec<(u64, &str)> {
        let rows = titles.iter().enumerate();
        rows.map(|(at, title)| (at as u64 + offset, title.as_str()))
            .collect()
    };
    let old = lists(&[("a", &numbered(0))]);
    assert_eq!(
        changes(&old, &lists(&[("a", &numbered(500))])),
        [structure(list("a"))]
    );
    // The same rows with other titles, as a filter that is typed gives.
    let mut renamed = numbered(0);
    renamed.iter_mut().for_each(|(_, title)| *title = "Anders");
    assert_eq!(
        changes(&old, &lists(&[("a", &renamed)])),
        [structure(list("a"))]
    );
}

#[test]
fn a_few_other_names_are_told_one_by_one() {
    let old = lists(&[("a", &[(1, "Een"), (2, "Twee"), (3, "Drie")])]);
    let new = lists(&[("a", &[(1, "Uno"), (2, "Twee"), (3, "Tres")])]);
    let name = |number| Change::Name(Some(Key::of(list("a").item(number))));
    assert_eq!(changes(&old, &new), [name(1), name(3)]);
}

#[test]
fn what_changed_under_the_keyboard_is_told_in_a_crowd_too() {
    let rows = |title: &'static str| -> Vec<(u64, &str)> {
        (0..20).map(|number| (number, title)).collect()
    };
    let focus = Some(list("a").item(4));
    let old = lists_with(&[("a", &rows("Oud"))], focus);
    let new = lists_with(&[("a", &rows("Nieuw"))], focus);
    assert_eq!(
        changes(&old, &new),
        [
            structure(list("a")),
            Change::Name(Some(Key::of(list("a").item(4))))
        ]
    );
}

#[test]
fn changes_all_over_are_told_once_of_the_panel() {
    let names = ["a", "b", "c", "d", "e", "f"];
    let all = |rows: &'static [(u64, &'static str)], upto: usize| {
        let filled = names.iter().enumerate();
        let filled = filled.map(|(at, name)| (*name, if at < upto { rows } else { &[] }));
        lists(&filled.collect::<Vec<_>>())
    };
    let none = all(&[], 0);
    let some = all(&[(1, "Een")], STRUCTURE_CHANGES_MOST);
    assert_eq!(changes(&none, &some).len(), STRUCTURE_CHANGES_MOST);
    let more = all(&[(1, "Een")], STRUCTURE_CHANGES_MOST + 1);
    assert_eq!(changes(&none, &more), [Change::Structure(None)]);
}

#[test]
fn a_switch_and_a_choice_are_told() {
    let mut frame = page();
    frame
        .add(Id::new("late"), Role::Switch, HERE)
        .name("Stil")
        .value(Value::Toggle(false));
    let old = open(&frame);
    let mut frame = Frame::default();
    // The same page with the switches over and the other tab chosen.
    for element in page().elements() {
        let words = page();
        let mut value = element.value;
        if element.id == MUTE.id {
            value = Value::Toggle(false);
        }
        if let Some(parent) = element.parent {
            frame.open(parent);
        }
        frame
            .add(element.id, element.role, element.visible)
            .name(words.name(element))
            .also(&[words.also(element)])
            .detail(words.detail(element))
            .disabled(element.disabled)
            .selected(element.selected != [NOTES.id, CLIPS.id].contains(&element.id))
            .value(value);
        if element.parent.is_some() {
            frame.close();
        }
    }
    frame
        .add(Id::new("late"), Role::Switch, HERE)
        .name("Stil")
        .value(Value::Toggle(true));
    let told = changes(&old, &open(&frame));
    let late = Key::of(Id::new("late"));
    assert_eq!(
        told,
        [
            Change::Selected(CLIPS),
            Change::Value(MUTE),
            Change::Value(late)
        ]
    );
}

#[test]
fn the_keyboard_is_followed_but_not_when_it_leaves() {
    let on = |id| Tree::build(&page(), &view(id));
    let (none, save, first) = (on(None), on(Some(SAVE.id)), on(Some(row(0).id)));
    assert_eq!(changes(&none, &save), [Change::Focus(SAVE)]);
    assert_eq!(changes(&save, &first), [Change::Focus(row(0))]);
    assert_eq!(changes(&save, &save), []);
    assert_eq!(changes(&save, &none), []);
}

#[test]
fn another_panel_is_told_as_a_whole() {
    let small = Tree::build(
        &page(),
        &crate::accessibility::View {
            shown: Target::Small,
            ..view(None)
        },
    );
    let opened = Tree::build(&page(), &view(Some(SAVE.id)));
    let whole = [Change::Structure(None), Change::Name(None)];
    assert_eq!(changes(&small, &opened)[..2], whole);
    assert_eq!(changes(&small, &opened)[2..], [Change::Focus(SAVE)]);
    assert_eq!(changes(&Tree::hidden(), &small), whole);
    // A panel that goes has no name left to tell.
    assert_eq!(changes(&opened, &Tree::hidden()), [Change::Structure(None)]);
    assert_eq!(changes(&Tree::hidden(), &Tree::hidden()), []);
}

#[test]
fn whatever_happens_the_events_are_few_and_about_what_is_there() {
    let titles = ["Een", "Twee", "Drie", "Vier"];
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let mut dice = Dice(28);
    let mut roll = || {
        let mut all = Vec::new();
        for name in names.iter().take(dice.roll(8)) {
            let count = dice.roll(12) as u64;
            let rows = (0..count).map(|number| (number, dice.pick(&titles)));
            all.push((*name, rows.collect::<Vec<_>>()));
        }
        let focus = list(dice.pick(&names)).item(dice.roll(12) as u64);
        let all: Vec<_> = all.iter().map(|(name, rows)| (*name, &rows[..])).collect();
        lists_with(&all, Some(focus))
    };
    let mut old = Tree::hidden();
    for _ in 0..500 {
        let new = roll();
        let told = changes(&old, &new);
        // A few per list that is not reported as a whole, and the focus.
        assert!(told.len() <= names.len() * SIBLING_CHANGES_MOST + STRUCTURE_CHANGES_MOST + 2);
        for change in &told {
            let key = match change {
                Change::Structure(key) | Change::Name(key) => *key,
                Change::Value(key) | Change::Selected(key) | Change::Focus(key) => Some(*key),
                Change::Announce(_) => None,
            };
            assert!(key.is_none_or(|key| new.node(key).is_some()));
        }
        old = new;
    }
}

#[test]
fn an_announcement_is_not_printed() {
    let printed = format!("{:?}", Change::Announce("geheim".to_owned()));
    assert!(!printed.contains("geheim"));
    let printed = format!("{:?}", Change::Structure(Some(LIST)));
    assert!(printed.starts_with("Structure"));
}
