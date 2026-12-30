//! Elements that programs held on to while the panel went on.

use std::thread;

use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IRangeValueProvider, IScrollItemProvider, ISelectionItemProvider,
    ISelectionProvider, IToggleProvider, IValueProvider, NavigateDirection_FirstChild,
    NavigateDirection_Parent, UIA_E_ELEMENTNOTAVAILABLE, UIA_InvokePatternId,
};
use windows::core::w;

use super::*;
use crate::accessibility::testing::{FIELD, LIST, MUTE, NOTES, SAVE, TABS, VOLUME, row, view};
use crate::geometry::Rect;
use crate::ui::{Frame, Role};

fn is_gone<T>(result: Result<T>) {
    let code = result.err().map(|error| error.code());
    assert_eq!(code, Some(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)));
}

/// Calls everything there is to call on elements that are gone.
fn everything_is_gone(stage: &Stage) {
    let save = stage.part(SAVE);
    let simple: IRawElementProviderSimple = save.cast().unwrap();
    is_gone(property(&save, UIA_NamePropertyId));
    // SAFETY: the objects are alive, only what they stand for is gone.
    unsafe {
        is_gone(simple.GetPatternProvider(UIA_InvokePatternId));
        is_gone(save.Navigate(NavigateDirection_Parent));
        is_gone(save.BoundingRectangle());
        is_gone(save.SetFocus());
        is_gone(stage.as_pattern::<IInvokeProvider>(SAVE).Invoke());
        is_gone(stage.as_pattern::<IToggleProvider>(MUTE).Toggle());
        is_gone(stage.as_pattern::<IToggleProvider>(MUTE).ToggleState());
        let field: IValueProvider = stage.as_pattern(FIELD);
        is_gone(field.SetValue(w!("Kaas")));
        is_gone(field.Value());
        is_gone(field.IsReadOnly());
        let volume: IRangeValueProvider = stage.as_pattern(VOLUME);
        is_gone(volume.SetValue(3.0));
        is_gone(volume.Value());
        is_gone(volume.Maximum());
        is_gone(volume.IsReadOnly());
        let notes: ISelectionItemProvider = stage.as_pattern(NOTES);
        is_gone(notes.Select());
        is_gone(notes.AddToSelection());
        is_gone(notes.RemoveFromSelection());
        is_gone(notes.IsSelected());
        is_gone(notes.SelectionContainer());
        let tabs: ISelectionProvider = stage.as_pattern(TABS);
        is_gone(tabs.GetSelection());
        is_gone(tabs.CanSelectMultiple());
        is_gone(tabs.IsSelectionRequired());
        is_gone(
            stage
                .as_pattern::<IScrollItemProvider>(row(2))
                .ScrollIntoView(),
        );
    }
    // Which element it was can still be asked.
    assert_eq!(identity(&save), Some(runtime_id(SAVE).to_vec()));
    assert_eq!((stage.requests(), stage.woken()), (vec![], 0));
}

#[test]
fn an_element_that_went_says_so() {
    let stage = Stage::page();
    let held = stage.part(SAVE);
    assert_eq!(name(&held), "Opslaan");
    stage.shared.set_tree(Arc::new(open(&Frame::default())));
    is_gone(property(&held, UIA_NamePropertyId));
    everything_is_gone(&stage);
    // The panel itself is still there, and so is the element once it is
    // drawn again.
    assert_eq!(name(&stage.root()), "Notch-paneel");
    stage.shared.set_tree(Arc::new(open(&page())));
    assert_eq!(name(&held), "Opslaan");
}

#[test]
fn a_panel_that_hides_takes_its_elements_with_it() {
    let stage = Stage::page();
    stage.shared.set_tree(Arc::new(Tree::hidden()));
    everything_is_gone(&stage);
}

#[test]
fn a_window_that_is_gone_takes_the_panel_with_it() {
    let stage = Stage::page();
    let root = stage.root();
    stage.shared.close();
    everything_is_gone(&stage);
    is_gone(property(&root, UIA_NamePropertyId));
    let fragment: IRawElementProviderFragment = root.cast().unwrap();
    let simple: IRawElementProviderSimple = root.cast().unwrap();
    // SAFETY: the objects are alive, only the window is gone.
    unsafe {
        is_gone(root.GetFocus());
        is_gone(root.ElementProviderFromPoint(150.0, 325.0));
        is_gone(fragment.Navigate(NavigateDirection_FirstChild));
        is_gone(fragment.BoundingRectangle());
        is_gone(fragment.SetFocus());
        is_gone(simple.HostRawElementProvider());
    }
    // A frame that was still being drawn does not bring it back.
    stage.shared.set_tree(Arc::new(open(&page())));
    everything_is_gone(&stage);
}

#[test]
fn what_was_asked_of_a_window_that_went_is_forgotten() {
    let stage = Stage::page();
    // SAFETY: the element is alive.
    unsafe { stage.as_pattern::<IInvokeProvider>(SAVE).Invoke() }.unwrap();
    stage.shared.close();
    assert_eq!(stage.requests(), []);
}

/// Goes through the panel the way a screen reader does, and reads what is
/// there. Any element may go at any moment.
fn walk(element: &IRawElementProviderFragment) -> usize {
    use windows::Win32::UI::Accessibility::NavigateDirection_NextSibling;
    let mut seen = 1;
    let _ = property(element, UIA_NamePropertyId);
    // SAFETY: the element is alive.
    let mut child = unsafe { element.Navigate(NavigateDirection_FirstChild) };
    while let Ok(element) = child {
        seen += walk(&element);
        // SAFETY: as above.
        child = unsafe { element.Navigate(NavigateDirection_NextSibling) };
    }
    seen
}

#[test]
fn programs_can_read_on_any_thread_while_the_panel_changes() {
    let stage = Stage::page();
    let mut short = Frame::default();
    let rect = Rect::new(30.0, 80.0, 200.0, 80.0);
    short.add(LIST.id, Role::List, rect).name("Leeg");
    let trees = [
        Arc::new(open(&page())),
        Arc::new(open(&short)),
        Arc::new(Tree::build(&page(), &view(Some(row(1).id)))),
        Arc::new(Tree::hidden()),
    ];
    thread::scope(|scope| {
        for _ in 0..4 {
            let shared = &stage.shared;
            scope.spawn(move || {
                for _ in 0..200 {
                    let root = IRawElementProviderFragment::from(Root::new(shared));
                    walk(&root);
                    let save = IInvokeProvider::from(Part::new(shared, SAVE));
                    // SAFETY: the element is alive. Whether what it stands
                    // for is there depends on the moment.
                    let _ = unsafe { save.Invoke() };
                }
            });
        }
        for tree in trees.iter().cycle().take(4_000) {
            stage.shared.set_tree(Arc::clone(tree));
            stage.requests();
        }
        stage.shared.set_tree(Arc::clone(&trees[0]));
    });
    let root = IRawElementProviderFragment::from(Root::new(&stage.shared));
    assert_eq!(walk(&root), 1 + trees[0].nodes().len());
}
