//! What an element says about itself, and the way from one to the next.

use windows::Win32::UI::Accessibility::{
    NavigateDirection_FirstChild, NavigateDirection_LastChild, NavigateDirection_NextSibling,
    NavigateDirection_Parent, NavigateDirection_PreviousSibling, Polite,
    ProviderOptions_ProviderOwnsSetFocus, ProviderOptions_ServerSideProvider,
    ProviderOptions_UseComThreading, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId,
    UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_EditControlTypeId,
    UIA_HasKeyboardFocusPropertyId, UIA_HeadingLevelPropertyId, UIA_HelpTextPropertyId,
    UIA_IsContentElementPropertyId, UIA_IsControlElementPropertyId, UIA_IsEnabledPropertyId,
    UIA_IsKeyboardFocusablePropertyId, UIA_IsOffscreenPropertyId, UIA_ListControlTypeId,
    UIA_ListItemControlTypeId, UIA_LiveSettingPropertyId, UIA_LocalizedControlTypePropertyId,
    UIA_PaneControlTypeId, UIA_PositionInSetPropertyId, UIA_ProgressBarControlTypeId,
    UIA_RuntimeIdPropertyId, UIA_SizeOfSetPropertyId, UIA_SliderControlTypeId,
    UIA_TabControlTypeId, UIA_TabItemControlTypeId, UIA_TextControlTypeId,
};

use super::*;
use crate::accessibility::View;
use crate::accessibility::testing::{
    CLIPS, DELETE, FIELD, LIST, LOADED, MUTE, NOTES, PIN, ROWS, SAVE, TABS, TITLE, VOLUME, row,
    view,
};
use crate::reveal::Target;
use crate::strings::Lang;

/// The tree of the page with the keyboard on an element.
fn with_focus(key: Key) -> Tree {
    Tree::build(&page(), &view(Some(key.id)))
}

#[test]
fn an_element_says_what_it_is_and_what_it_is_called() {
    let stage = Stage::page();
    let expected: [(Key, UIA_CONTROLTYPE_ID, &str, &str); 13] = [
        (TITLE, UIA_TextControlTypeId, "Vandaag", ""),
        (TABS, UIA_TabControlTypeId, "Weergave", ""),
        (NOTES, UIA_TabItemControlTypeId, "Notities", ""),
        (LIST, UIA_ListControlTypeId, "Afspraken", ""),
        (
            row(0),
            UIA_ListItemControlTypeId,
            "Tandarts, Vandaag, 14:15",
            "",
        ),
        (
            SAVE,
            UIA_ButtonControlTypeId,
            "Opslaan",
            "Bewaart de notitie",
        ),
        (PIN, UIA_ButtonControlTypeId, "Vastzetten", ""),
        (DELETE, UIA_ButtonControlTypeId, "Verwijderen", ""),
        (MUTE, UIA_ButtonControlTypeId, "Dempen", ""),
        (VOLUME, UIA_SliderControlTypeId, "Volume", ""),
        (LOADED, UIA_ProgressBarControlTypeId, "Geladen", ""),
        (FIELD, UIA_EditControlTypeId, "Titel", ""),
        (CLIPS, UIA_TabItemControlTypeId, "Klembord", ""),
    ];
    for (key, control, called, help) in expected {
        let part = stage.part(key);
        let is = number(&part, UIA_ControlTypePropertyId);
        assert_eq!(is, Some(control.0), "{called}");
        assert_eq!(name(&part), called);
        assert_eq!(text(&part, UIA_HelpTextPropertyId), help, "{called}");
        assert_eq!(flag(&part, UIA_IsControlElementPropertyId), Some(true));
        assert_eq!(flag(&part, UIA_IsContentElementPropertyId), Some(true));
    }
    let kind = UIA_LocalizedControlTypePropertyId;
    assert_eq!(text(&stage.part(MUTE), kind), "schakelaar");
    // For the others Windows has the words itself.
    assert!(property(&stage.part(SAVE), kind).unwrap().is_empty());
}

#[test]
fn an_element_says_how_it_stands() {
    let stage = Stage::new(with_focus(SAVE));
    let (save, delete) = (stage.part(SAVE), stage.part(DELETE));
    let (title, below) = (stage.part(TITLE), stage.part(row(2)));
    let focused = UIA_HasKeyboardFocusPropertyId;
    let focusable = UIA_IsKeyboardFocusablePropertyId;
    assert_eq!(flag(&save, UIA_IsEnabledPropertyId), Some(true));
    assert_eq!(flag(&delete, UIA_IsEnabledPropertyId), Some(false));
    assert_eq!(flag(&save, focusable), Some(true));
    assert_eq!(flag(&delete, focusable), Some(false));
    assert_eq!(flag(&title, focusable), Some(false));
    assert_eq!(flag(&save, focused), Some(true));
    assert_eq!(flag(&below, focused), Some(false));
    assert_eq!(flag(&save, UIA_IsOffscreenPropertyId), Some(false));
    assert_eq!(flag(&below, UIA_IsOffscreenPropertyId), Some(true));
}

#[test]
fn a_row_says_its_place_and_a_header_its_level() {
    let stage = Stage::page();
    let place = |key| {
        let part = stage.part(key);
        let place = number(&part, UIA_PositionInSetPropertyId);
        place.zip(number(&part, UIA_SizeOfSetPropertyId))
    };
    assert_eq!(place(row(1)), Some((2, ROWS as i32)));
    assert_eq!(place(CLIPS), Some((2, 2)));
    assert_eq!(place(SAVE), None);
    let level = |key| number(&stage.part(key), UIA_HeadingLevelPropertyId);
    // The second level, where the first is 80051.
    assert_eq!(level(TITLE), Some(80_052));
    assert_eq!(level(SAVE), None);
}

#[test]
fn the_news_is_said_when_there_is_a_pause() {
    let stage = Stage::new(open(&page()).with_news("Gekopieerd"));
    let news = stage.part(Tree::NEWS);
    assert_eq!(number(&news, UIA_LiveSettingPropertyId), Some(Polite.0));
    assert_eq!(name(&news), "Gekopieerd");
    assert_eq!(number(&stage.part(TITLE), UIA_LiveSettingPropertyId), None);
}

#[test]
fn a_property_nobody_has_is_empty() {
    let stage = Stage::page();
    for id in [
        UIA_RuntimeIdPropertyId,
        UIA_PROPERTY_ID(1),
        UIA_PROPERTY_ID(-1),
    ] {
        assert!(property(&stage.part(SAVE), id).unwrap().is_empty());
        assert!(property(&stage.root(), id).unwrap().is_empty());
    }
}

#[test]
fn elements_are_told_apart_and_stay_the_same() {
    let stage = Stage::page();
    let mut seen = std::collections::HashSet::new();
    for node in open(&page()).nodes() {
        let (first, again) = (stage.part(node.key), stage.part(node.key));
        assert_eq!(identity(&first), identity(&again));
        assert!(seen.insert(identity(&first).unwrap()));
        let id = text(&first, UIA_AutomationIdPropertyId);
        assert_eq!(id, format!("{:016x}", node.key.id.raw()));
    }
    // Windows makes up the one of the window.
    let root = stage.root().cast().unwrap();
    assert_eq!(identity(&root), None);
}

#[test]
fn the_panel_is_a_pane_with_a_name() {
    for (shown, called) in [
        (Target::Small, "Notch"),
        (Target::Open, "Notch-paneel"),
        (Target::Hidden, ""),
    ] {
        let tree = Tree::build(
            &page(),
            &View {
                shown,
                lang: Lang::Nl,
                ..view(None)
            },
        );
        let root = Stage::new(tree).root();
        let visible = shown != Target::Hidden;
        let pane = Some(UIA_PaneControlTypeId.0);
        assert_eq!(number(&root, UIA_ControlTypePropertyId), pane);
        assert_eq!(name(&root), called);
        assert_eq!(text(&root, UIA_AutomationIdPropertyId), "notch");
        for id in [
            UIA_IsControlElementPropertyId,
            UIA_IsContentElementPropertyId,
        ] {
            assert_eq!(flag(&root, id), Some(visible));
        }
        assert_eq!(flag(&root, UIA_IsOffscreenPropertyId), Some(!visible));
    }
}

#[test]
fn a_hidden_panel_leads_nowhere() {
    let stage = Stage::new(Tree::hidden());
    let root = stage.root();
    let whole: IRawElementProviderFragment = root.cast().unwrap();
    assert!(go(&whole, NavigateDirection_FirstChild).is_none());
    assert!(go(&whole, NavigateDirection_LastChild).is_none());
    // SAFETY: the element is alive.
    let (focus, rect) = unsafe { (root.GetFocus(), whole.BoundingRectangle().unwrap()) };
    assert_eq!(focus.unwrap_err().code(), HRESULT(0));
    assert_eq!((rect.width, rect.height), (0.0, 0.0));
}

#[test]
fn every_way_from_every_element_leads_where_the_tree_says() {
    let stage = Stage::page();
    let tree = open(&page());
    let key = |at: Option<usize>| at.and_then(|at| tree.get(at)).map(|node| node.key);
    let leads = |from: Key, direction, to: Option<Key>| {
        let found = go(&stage.part(from), direction);
        match to {
            Some(to) => assert!(is(found, to), "{from:?} {direction:?}"),
            None => assert!(found.is_none(), "{from:?} {direction:?}"),
        }
    };
    for (at, node) in tree.nodes().iter().enumerate() {
        let from = node.key;
        leads(
            from,
            NavigateDirection_FirstChild,
            key(node.children.first().copied()),
        );
        leads(
            from,
            NavigateDirection_LastChild,
            key(node.children.last().copied()),
        );
        leads(
            from,
            NavigateDirection_NextSibling,
            key(tree.neighbour(at, true)),
        );
        leads(
            from,
            NavigateDirection_PreviousSibling,
            key(tree.neighbour(at, false)),
        );
        let parent = go(&stage.part(from), NavigateDirection_Parent).unwrap();
        match node.parent {
            Some(_) => assert!(is(Some(parent), key(node.parent).unwrap())),
            // Above the topmost elements is the panel itself.
            None => assert_eq!(name(&parent), "Notch-paneel"),
        }
    }
}

#[test]
fn the_panel_leads_to_its_first_and_last_element_and_not_out_of_the_window() {
    let stage = Stage::page();
    let root: IRawElementProviderFragment = stage.root().cast().unwrap();
    assert!(is(go(&root, NavigateDirection_FirstChild), TITLE));
    assert!(is(go(&root, NavigateDirection_LastChild), FIELD));
    for direction in [
        NavigateDirection_Parent,
        NavigateDirection_NextSibling,
        NavigateDirection_PreviousSibling,
        NavigateDirection(9),
    ] {
        assert!(go(&root, direction).is_none());
    }
    assert!(go(&stage.part(TABS), NavigateDirection(9)).is_none());
}

#[test]
fn every_element_leads_back_to_the_panel() {
    let stage = Stage::page();
    for element in [stage.part(row(1)), stage.root().cast().unwrap()] {
        // SAFETY: the element is alive.
        let root = unsafe { element.FragmentRoot() }.unwrap();
        assert_eq!(name(&root), "Notch-paneel");
        // SAFETY: as above.
        let inner = unsafe { element.GetEmbeddedFragmentRoots() };
        assert!(inner.unwrap().is_null());
    }
}

#[test]
fn an_element_lies_where_it_is_drawn_and_is_found_there() {
    let stage = Stage::page();
    let root = stage.root();
    let tree = open(&page());
    let rect = |element: &IRawElementProviderFragment| {
        // SAFETY: the element is alive.
        let rect = unsafe { element.BoundingRectangle() }.unwrap();
        [rect.left, rect.top, rect.width, rect.height]
    };
    assert_eq!(rect(&root.cast().unwrap()), [130.0, 50.0, 600.0, 450.0]);
    assert_eq!(rect(&stage.part(SAVE)), [145.0, 320.0, 90.0, 42.0]);
    assert_eq!(rect(&stage.part(row(2))), [0.0; 4]);
    // SAFETY: the element is alive and any point may be asked for.
    let at = |x, y| unsafe { root.ElementProviderFromPoint(x, y) };
    for node in tree.nodes().iter().filter(|node| node.children.is_empty()) {
        if !node.rect.is_empty() {
            let (x, y) = (
                f64::from(node.rect.left) + 0.5,
                f64::from(node.rect.top) + 0.9,
            );
            assert!(is(at(x, y).ok(), node.key), "{:?}", node.role);
        }
    }
    // Between the elements is the panel, and beside it nothing.
    assert_eq!(name(&at(131.0, 51.0).unwrap()), "Notch-paneel");
    for (x, y) in [(129.0, 60.0), (5e12, 60.0), (f64::NAN, f64::NAN)] {
        assert_eq!(at(x, y).unwrap_err().code(), HRESULT(0));
    }
}

#[test]
fn the_panel_knows_where_the_keyboard_is() {
    let focus = |tree| {
        let root = Stage::new(tree).root();
        // SAFETY: the element is alive.
        unsafe { root.GetFocus() }
    };
    assert!(is(focus(with_focus(row(1))).ok(), row(1)));
    let none = focus(open(&page())).unwrap_err();
    assert_eq!(none.code(), HRESULT(0));
}

#[test]
fn all_objects_ask_to_be_called_by_the_rules_of_com() {
    let stage = Stage::page();
    let wanted = ProviderOptions_ServerSideProvider.0
        | ProviderOptions_UseComThreading.0
        | ProviderOptions_ProviderOwnsSetFocus.0;
    for element in [stage.part(SAVE), stage.root().cast().unwrap()] {
        let element: IRawElementProviderSimple = element.cast().unwrap();
        // SAFETY: the element is alive.
        assert_eq!(unsafe { element.ProviderOptions() }.unwrap().0, wanted);
    }
    // Only the panel stands for a window, and this one has none.
    let element: IRawElementProviderSimple = stage.part(SAVE).cast().unwrap();
    // SAFETY: the element is alive.
    let host = unsafe { element.HostRawElementProvider() };
    assert_eq!(host.unwrap_err().code(), HRESULT(0));
}
