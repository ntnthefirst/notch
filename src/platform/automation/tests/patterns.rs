//! What can be done with an element, and what the window is asked for it.

use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IRangeValueProvider, IScrollItemProvider, ISelectionItemProvider,
    ISelectionProvider, IToggleProvider, IValueProvider, ToggleState_Off, ToggleState_On,
    UIA_E_ELEMENTNOTENABLED, UIA_E_INVALIDOPERATION, UIA_PATTERN_ID, UIA_TextPatternId,
};
use windows::core::{Error, IUnknown, PCWSTR, w};

use super::super::values::pattern_id;
use super::*;
use crate::accessibility::Pattern;
use crate::accessibility::testing::{
    CLIPS, DELETE, FIELD, LIST, LOADED, MUTE, NOTES, PIN, SAVE, TABS, TITLE, TYPED, VOLUME, row,
};
use crate::theme::accessibility::REQUESTS_MOST;
use crate::ui::Action;

fn pattern(element: &impl Interface, id: UIA_PATTERN_ID) -> Option<IUnknown> {
    let element: IRawElementProviderSimple = element.cast().unwrap();
    // SAFETY: the element is alive and any number may be asked for.
    match unsafe { element.GetPatternProvider(id) } {
        Ok(pattern) => Some(pattern),
        Err(error) => {
            assert_eq!(error.code(), HRESULT(0));
            None
        }
    }
}

fn is_error(error: &Error, code: u32) -> bool {
    error.code() == HRESULT(code as i32)
}

const fn activate(key: Key) -> Request {
    Request::Act(Action::Activate(key.id))
}

#[test]
fn an_element_offers_the_patterns_of_its_node_and_no_others() {
    let stage = Stage::page();
    for node in open(&page()).nodes() {
        let part = stage.part(node.key);
        for wanted in Pattern::ALL {
            let offered = pattern(&part, pattern_id(wanted));
            let has = node.patterns.has(wanted);
            assert_eq!(offered.is_some(), has, "{:?} {wanted:?}", node.role);
        }
        assert!(pattern(&part, UIA_TextPatternId).is_none());
        assert!(pattern(&part, UIA_PATTERN_ID(0)).is_none());
    }
    assert!(pattern(&stage.root(), pattern_id(Pattern::Invoke)).is_none());
}

#[test]
fn what_is_offered_can_be_used_as_what_was_asked_for() {
    let stage = Stage::page();
    let offered = |key, wanted| pattern(&stage.part(key), pattern_id(wanted)).unwrap();
    offered(SAVE, Pattern::Invoke)
        .cast::<IInvokeProvider>()
        .unwrap();
    offered(MUTE, Pattern::Toggle)
        .cast::<IToggleProvider>()
        .unwrap();
    offered(FIELD, Pattern::Value)
        .cast::<IValueProvider>()
        .unwrap();
    offered(VOLUME, Pattern::RangeValue)
        .cast::<IRangeValueProvider>()
        .unwrap();
    offered(NOTES, Pattern::SelectionItem)
        .cast::<ISelectionItemProvider>()
        .unwrap();
    offered(TABS, Pattern::Selection)
        .cast::<ISelectionProvider>()
        .unwrap();
    offered(row(0), Pattern::ScrollItem)
        .cast::<IScrollItemProvider>()
        .unwrap();
}

#[test]
fn a_press_is_a_click_and_wakes_the_window() {
    let stage = Stage::page();
    let save: IInvokeProvider = stage.as_pattern(SAVE);
    let lunch: IInvokeProvider = stage.as_pattern(row(1));
    // SAFETY: the elements are alive.
    unsafe {
        save.Invoke().unwrap();
        lunch.Invoke().unwrap();
    }
    assert_eq!(stage.woken(), 2);
    assert_eq!(stage.requests(), [activate(SAVE), activate(row(1))]);
    assert_eq!(stage.requests(), []);
}

#[test]
fn a_switch_tells_its_state_and_is_toggled() {
    let stage = Stage::page();
    let mute: IToggleProvider = stage.as_pattern(MUTE);
    let pin: IToggleProvider = stage.as_pattern(PIN);
    // SAFETY: the elements are alive.
    unsafe {
        assert_eq!(mute.ToggleState().unwrap(), ToggleState_On);
        assert_eq!(pin.ToggleState().unwrap(), ToggleState_Off);
        mute.Toggle().unwrap();
        pin.Toggle().unwrap();
    }
    assert_eq!(stage.requests(), [activate(MUTE), activate(PIN)]);
}

#[test]
fn a_field_is_read_and_filled() {
    let stage = Stage::page();
    let field: IValueProvider = stage.as_pattern(FIELD);
    // Half of a pair of UTF-16 units is not text.
    let broken = [0xD800_u16, 0];
    // SAFETY: the element is alive, and so are the texts, which end in a
    // zero.
    unsafe {
        assert_eq!(field.Value().unwrap().to_string(), TYPED);
        assert!(!field.IsReadOnly().unwrap().as_bool());
        field.SetValue(w!("Kaas")).unwrap();
        for wrong in [PCWSTR::null(), PCWSTR(broken.as_ptr())] {
            assert_eq!(field.SetValue(wrong).unwrap_err().code(), E_INVALIDARG);
        }
    }
    let typed = Request::Type {
        id: FIELD.id,
        text: "Kaas".to_owned(),
    };
    assert_eq!(stage.requests(), [typed]);
}

#[test]
fn a_slider_tells_its_range_and_is_moved() {
    let stage = Stage::page();
    let volume: IRangeValueProvider = stage.as_pattern(VOLUME);
    // SAFETY: the element is alive.
    unsafe {
        assert_eq!(volume.Value().unwrap(), 40.0);
        assert_eq!(volume.Minimum().unwrap(), 0.0);
        assert_eq!(volume.Maximum().unwrap(), 100.0);
        assert_eq!(volume.SmallChange().unwrap(), 5.0);
        assert_eq!(volume.LargeChange().unwrap(), 5.0);
        assert!(!volume.IsReadOnly().unwrap().as_bool());
        volume.SetValue(72.0).unwrap();
        let error = volume.SetValue(100.5).unwrap_err();
        assert_eq!(error.code(), E_INVALIDARG);
    }
    let moved = Request::Act(Action::Adjust {
        id: VOLUME.id,
        value: 70.0,
        done: true,
    });
    assert_eq!(stage.requests(), [moved]);
}

#[test]
fn a_progress_bar_is_only_read() {
    let stage = Stage::page();
    let loaded: IRangeValueProvider = stage.as_pattern(LOADED);
    // SAFETY: the element is alive.
    unsafe {
        assert_eq!(loaded.Value().unwrap(), 0.25);
        assert!(loaded.IsReadOnly().unwrap().as_bool());
        let error = loaded.SetValue(0.5).unwrap_err();
        assert!(is_error(&error, UIA_E_INVALIDOPERATION));
    }
    assert_eq!(stage.requests(), []);
}

#[test]
fn a_tab_is_chosen_within_its_row() {
    let stage = Stage::page();
    let notes: ISelectionItemProvider = stage.as_pattern(NOTES);
    let clips: ISelectionItemProvider = stage.as_pattern(CLIPS);
    // SAFETY: the elements are alive.
    unsafe {
        assert!(notes.IsSelected().unwrap().as_bool());
        assert!(!clips.IsSelected().unwrap().as_bool());
        assert_eq!(name(&clips.SelectionContainer().unwrap()), "Weergave");
        clips.Select().unwrap();
        assert_eq!(stage.requests(), [activate(CLIPS)]);
        // It is chosen already, or not chosen anyway.
        notes.Select().unwrap();
        notes.AddToSelection().unwrap();
        clips.RemoveFromSelection().unwrap();
        // One at a time, and always one.
        for refused in [clips.AddToSelection(), notes.RemoveFromSelection()] {
            assert!(is_error(&refused.unwrap_err(), UIA_E_INVALIDOPERATION));
        }
    }
    assert_eq!(stage.requests(), []);
}

/// The names of the chosen elements of a list or a row of tabs.
fn selection(container: &ISelectionProvider) -> Vec<String> {
    // SAFETY: the element is alive. The array is ours, holds COM pointers
    // and is read within its bounds; each read adds a reference, which the
    // value it is put in gives back.
    unsafe {
        let array = container.GetSelection().unwrap();
        let ends = SafeArrayGetLBound(array, 1).unwrap()..=SafeArrayGetUBound(array, 1).unwrap();
        let read = |at: i32| {
            let mut element = None::<IUnknown>;
            SafeArrayGetElement(array, &at, (&raw mut element).cast()).unwrap();
            name(&element.unwrap())
        };
        let names = ends.map(read).collect();
        SafeArrayDestroy(array).unwrap();
        names
    }
}

#[test]
fn a_list_and_a_row_of_tabs_say_what_is_chosen() {
    let stage = Stage::page();
    let tabs: ISelectionProvider = stage.as_pattern(TABS);
    let list: ISelectionProvider = stage.as_pattern(LIST);
    assert_eq!(selection(&tabs), ["Notities"]);
    assert_eq!(selection(&list), ["Lunch, Vandaag, 14:15"]);
    // SAFETY: the elements are alive.
    unsafe {
        assert!(tabs.IsSelectionRequired().unwrap().as_bool());
        assert!(!list.IsSelectionRequired().unwrap().as_bool());
        assert!(!list.CanSelectMultiple().unwrap().as_bool());
    }
    // A row that is not in a list has nothing to be chosen in.
    let alone: ISelectionItemProvider = stage.as_pattern(SAVE);
    // SAFETY: the element is alive.
    let container = unsafe { alone.SelectionContainer() };
    assert_eq!(container.unwrap_err().code(), HRESULT(0));
}

#[test]
fn a_row_out_of_view_is_scrolled_to_and_an_element_gets_the_keyboard() {
    let stage = Stage::page();
    let below: IScrollItemProvider = stage.as_pattern(row(2));
    // SAFETY: the elements are alive.
    unsafe {
        below.ScrollIntoView().unwrap();
        stage.part(SAVE).SetFocus().unwrap();
        let error = stage.part(TITLE).SetFocus().unwrap_err();
        assert!(is_error(&error, UIA_E_INVALIDOPERATION));
        let root: IRawElementProviderFragment = stage.root().cast().unwrap();
        let error = root.SetFocus().unwrap_err();
        assert!(is_error(&error, UIA_E_INVALIDOPERATION));
    }
    let wanted = [Request::Reveal(row(2).id), Request::Focus(SAVE.id)];
    assert_eq!(stage.requests(), wanted);
}

#[test]
fn what_an_element_cannot_do_is_refused_and_asks_nothing() {
    let stage = Stage::page();
    let refused = |result: Result<()>, code| {
        assert!(is_error(&result.unwrap_err(), code));
    };
    let title: IInvokeProvider = stage.as_pattern(TITLE);
    let delete: IInvokeProvider = stage.as_pattern(DELETE);
    let save: IToggleProvider = stage.as_pattern(SAVE);
    let number: IRangeValueProvider = stage.as_pattern(SAVE);
    let words: IValueProvider = stage.as_pattern(SAVE);
    // SAFETY: the elements are alive.
    unsafe {
        refused(title.Invoke(), UIA_E_INVALIDOPERATION);
        refused(delete.Invoke(), UIA_E_ELEMENTNOTENABLED);
        refused(save.Toggle(), UIA_E_INVALIDOPERATION);
        refused(save.ToggleState().map(drop), UIA_E_INVALIDOPERATION);
        refused(number.Value().map(drop), UIA_E_INVALIDOPERATION);
        refused(words.Value().map(drop), UIA_E_INVALIDOPERATION);
        refused(words.SetValue(w!("a")), UIA_E_INVALIDOPERATION);
    }
    assert_eq!((stage.requests(), stage.woken()), (vec![], 0));
}

#[test]
fn a_panel_that_does_not_keep_up_refuses_more() {
    let stage = Stage::page();
    let save: IInvokeProvider = stage.as_pattern(SAVE);
    // SAFETY: the element is alive.
    unsafe {
        for _ in 0..REQUESTS_MOST {
            save.Invoke().unwrap();
        }
        assert!(is_error(
            &save.Invoke().unwrap_err(),
            UIA_E_INVALIDOPERATION
        ));
        assert_eq!(stage.requests().len(), REQUESTS_MOST);
        save.Invoke().unwrap();
    }
}
