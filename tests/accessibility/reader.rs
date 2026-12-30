//! What a screen reader does: it finds the panel, goes through it, uses
//! what it finds and listens to what changes.

use notch::accessibility::Request;
use notch::platform::com::{Apartment, Threading};
use notch::ui::{Action, Id};
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationRangeValuePattern, IUIAutomationScrollItemPattern,
    IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern, IUIAutomationTreeWalker,
    IUIAutomationValuePattern, ToggleState_Off, ToggleState_On, TreeScope_Descendants,
    UIA_E_ELEMENTNOTAVAILABLE, UIA_InvokePatternId, UIA_ListControlTypeId, UIA_NamePropertyId,
    UIA_PATTERN_ID, UIA_PaneControlTypeId, UIA_RangeValuePatternId, UIA_ScrollItemPatternId,
    UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ToggleToggleStatePropertyId,
    UIA_ValuePatternId,
};
use windows::core::{BSTR, HRESULT, Interface, Result, VARIANT};

use crate::ears::{Ears, Heard};
use crate::page::{LIST, MUTE, REMOVE, SAVE, TITLE, VIEW, VOLUME};
use crate::panel::Running;
use crate::wait_for;

/// Does everything there is to do, in an order that leaves something to
/// see at each step.
pub fn go_through(panel: &Running) {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    // Two frames before there is anyone to read them.
    panel.show(true);
    panel.show(false);
    wait_for("two frames", || {
        (panel.log.lock().unwrap().frames == 2).then_some(())
    });
    let reader = Reader::new(panel);
    reader.finds_nothing_in_a_hidden_panel();
    panel.show(true);
    reader.finds_the_panel_on_the_desktop();
    reader.reads_what_is_drawn();
    reader.presses_and_hears_the_answer();
    reader.changes_values();
    reader.goes_to_a_row_out_of_view();
    reader.is_told_that_a_button_went();
    reader.is_called_on_the_thread_of_the_window();
    reader.loses_the_panel_when_it_hides();
    reader.outlives_the_window();
}

struct Reader<'a> {
    panel: &'a Running,
    automation: IUIAutomation,
}

impl<'a> Reader<'a> {
    fn new(panel: &'a Running) -> Self {
        // SAFETY: COM is there on this thread, and the class makes objects
        // with this interface.
        let automation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) };
        Self {
            panel,
            automation: automation.unwrap(),
        }
    }

    /// What UI Automation has for the window.
    fn root(&self) -> IUIAutomationElement {
        // SAFETY: the client is alive, and the call checks the window.
        unsafe { self.automation.ElementFromHandle(self.panel.window.hwnd()) }.unwrap()
    }

    /// The element with this name, found the way a client looks for one.
    fn find(&self, called: &str) -> IUIAutomationElement {
        let called = VARIANT::from(called);
        // SAFETY: all objects are alive, and the value is a text, as names
        // are.
        unsafe {
            let is_it = self
                .automation
                .CreatePropertyCondition(UIA_NamePropertyId, &called)
                .unwrap();
            self.root()
                .FindFirst(TreeScope_Descendants, &is_it)
                .unwrap()
        }
    }

    /// The names of what is in `element`, and how deep each lies.
    fn outline(&self, element: &IUIAutomationElement) -> Vec<(usize, String)> {
        // SAFETY: the client is alive.
        let walker = unsafe { self.automation.ControlViewWalker() }.unwrap();
        let mut out = Vec::new();
        for_each_child(&walker, element, 1, &mut |child, depth| {
            out.push((depth, name(child)));
        });
        out
    }

    /// Whether going through the desktop leads to the panel.
    fn is_on_the_desktop(&self) -> bool {
        // SAFETY: the client is alive.
        let (desktop, walker) = unsafe {
            (
                self.automation.GetRootElement().unwrap(),
                self.automation.ControlViewWalker().unwrap(),
            )
        };
        // SAFETY: the elements are alive.
        let mut next = unsafe { walker.GetFirstChildElement(&desktop) };
        while let Ok(window) = next {
            // SAFETY: as above. A window can go while it is looked at.
            let handle = unsafe { window.CurrentNativeWindowHandle() };
            if handle.is_ok_and(|handle| handle == self.panel.window.hwnd()) {
                return true;
            }
            // SAFETY: as above.
            next = unsafe { walker.GetNextSiblingElement(&window) };
        }
        false
    }

    /// Waits until the window was asked exactly this, and forgets it.
    fn was_asked(&self, wanted: &[Request]) {
        let log = &self.panel.log;
        wait_for("the request", || {
            (log.lock().unwrap().requests.len() >= wanted.len()).then_some(())
        });
        let asked = std::mem::take(&mut log.lock().unwrap().requests);
        assert_eq!(asked, wanted);
    }

    fn finds_nothing_in_a_hidden_panel(&self) {
        assert!(!self.is_on_the_desktop());
        let root = self.root();
        // SAFETY: the element is alive.
        unsafe {
            assert!(root.CurrentIsOffscreen().unwrap().as_bool());
            assert!(!root.CurrentIsControlElement().unwrap().as_bool());
        }
        assert_eq!(self.outline(&root), []);
    }

    fn finds_the_panel_on_the_desktop(&self) {
        wait_for("the panel", || self.is_on_the_desktop().then_some(()));
        let root = self.root();
        assert_eq!(name(&root), "Notch-paneel");
        // SAFETY: the elements are alive.
        unsafe {
            assert_eq!(root.CurrentControlType().unwrap(), UIA_PaneControlTypeId);
            assert_eq!(root.CurrentAutomationId().unwrap(), "notch");
            assert!(!root.CurrentIsOffscreen().unwrap().as_bool());
            let list = self.find("Afspraken");
            assert_eq!(list.CurrentControlType().unwrap(), UIA_ListControlTypeId);
            let kind = self.find("Dempen").CurrentLocalizedControlType();
            assert_eq!(kind.unwrap(), "schakelaar");
        }
    }

    fn reads_what_is_drawn(&self) {
        let read = self.outline(&self.root());
        assert_eq!(read, self.panel.log.lock().unwrap().outline);
        let has = |name: &str| read.iter().any(|(_, read)| read == name);
        for name in ["Weergave", "Week", "Opslaan", "Volume", "Titel"] {
            assert!(has(name), "{name}");
        }
        assert!(has("Afspraak 12, 14:15"));
        // The middle of an element leads back to it.
        // SAFETY: the elements are alive and `rect` is plain numbers.
        let found = unsafe {
            let rect = self.find("Opslaan").CurrentBoundingRectangle().unwrap();
            let middle = POINT {
                x: (rect.left + rect.right) / 2,
                y: (rect.top + rect.bottom) / 2,
            };
            self.automation.ElementFromPoint(middle).unwrap()
        };
        assert_eq!(name(&found), "Opslaan");
    }

    fn presses_and_hears_the_answer(&self) {
        let ears = self.listen();
        let save = self.find("Opslaan");
        let invoke: IUIAutomationInvokePattern = pattern(&save, UIA_InvokePatternId);
        // SAFETY: the element is alive.
        unsafe { invoke.Invoke() }.unwrap();
        self.was_asked(&[activate(SAVE)]);
        ears.hear(&Heard::Said("Opgeslagen".to_owned()));
        let mute = self.find("Dempen");
        let toggle: IUIAutomationTogglePattern = pattern(&mute, UIA_TogglePatternId);
        // SAFETY: the element is alive.
        unsafe {
            assert_eq!(toggle.CurrentToggleState().unwrap(), ToggleState_Off);
            toggle.Toggle().unwrap();
        }
        self.was_asked(&[activate(MUTE)]);
        ears.hear(&Heard::Property(
            UIA_ToggleToggleStatePropertyId,
            "Dempen".to_owned(),
        ));
        // SAFETY: as above.
        let now = unsafe { toggle.CurrentToggleState() };
        assert_eq!(now.unwrap(), ToggleState_On);
        self.stop_listening();
    }

    fn changes_values(&self) {
        let volume: IUIAutomationRangeValuePattern =
            pattern(&self.find("Volume"), UIA_RangeValuePatternId);
        let title: IUIAutomationValuePattern = pattern(&self.find("Titel"), UIA_ValuePatternId);
        let week: IUIAutomationSelectionItemPattern =
            pattern(&self.find("Week"), UIA_SelectionItemPatternId);
        // SAFETY: the elements are alive.
        unsafe {
            assert_eq!(volume.CurrentValue().unwrap(), 40.0);
            volume.SetValue(71.0).unwrap();
            assert_eq!(title.CurrentValue().unwrap(), "Melk");
            title.SetValue(&BSTR::from("Kaas")).unwrap();
            assert!(!week.CurrentIsSelected().unwrap().as_bool());
            week.Select().unwrap();
        }
        let moved = Action::Adjust {
            id: VOLUME,
            value: 70.0,
            done: true,
        };
        let typed = Request::Type {
            id: TITLE,
            text: "Kaas".to_owned(),
        };
        self.was_asked(&[Request::Act(moved), typed, activate(VIEW.item(1))]);
        // SAFETY: as above.
        wait_for("the new values", || unsafe {
            let there = volume.CurrentValue().unwrap() == 70.0
                && title.CurrentValue().unwrap() == "Kaas"
                && week.CurrentIsSelected().unwrap().as_bool();
            there.then_some(())
        });
    }

    fn goes_to_a_row_out_of_view(&self) {
        let row = self.find("Afspraak 9, 14:15");
        let scroll: IUIAutomationScrollItemPattern = pattern(&row, UIA_ScrollItemPatternId);
        // SAFETY: the elements are alive.
        unsafe {
            assert!(row.CurrentIsOffscreen().unwrap().as_bool());
            scroll.ScrollIntoView().unwrap();
        }
        let ninth = LIST.item(8);
        self.was_asked(&[Request::Reveal(ninth)]);
        // SAFETY: as above.
        wait_for("the row", || unsafe {
            (!row.CurrentIsOffscreen().unwrap().as_bool()).then_some(())
        });
        // SAFETY: as above.
        unsafe { row.SetFocus() }.unwrap();
        self.was_asked(&[Request::Focus(ninth)]);
        // SAFETY: as above.
        wait_for("the keyboard", || unsafe {
            row.CurrentHasKeyboardFocus()
                .unwrap()
                .as_bool()
                .then_some(())
        });
    }

    fn is_told_that_a_button_went(&self) {
        let ears = self.listen();
        let remove = self.find("Verwijderen");
        let invoke: IUIAutomationInvokePattern = pattern(&remove, UIA_InvokePatternId);
        // SAFETY: the element is alive.
        unsafe { invoke.Invoke() }.unwrap();
        self.was_asked(&[activate(REMOVE)]);
        ears.hear(&Heard::Restructured("Notch-paneel".to_owned()));
        // SAFETY: the object is alive, what it stands for is not.
        unsafe {
            is_gone(remove.CurrentName());
            is_gone(invoke.Invoke());
        }
        self.stop_listening();
    }

    /// What the option for COM threading promises.
    fn is_called_on_the_thread_of_the_window(&self) {
        let callers = &self.panel.log.lock().unwrap().callers;
        let window = self.panel.thread();
        assert!(!callers.is_empty());
        assert!(callers.iter().all(|&caller| caller == window));
    }

    fn loses_the_panel_when_it_hides(&self) {
        let save = self.find("Opslaan");
        self.panel.show(false);
        // SAFETY: the object is alive.
        wait_for("the panel to hide", || unsafe { save.CurrentName().err() });
        // SAFETY: as above.
        is_gone(unsafe { save.CurrentName() });
        assert!(!self.is_on_the_desktop());
        assert_eq!(self.outline(&self.root()), []);
        self.panel.show(true);
        // SAFETY: as above.
        wait_for("the panel", || unsafe { save.CurrentName().ok() });
        assert_eq!(name(&save), "Opslaan");
    }

    fn outlives_the_window(&self) {
        let (root, save) = (self.root(), self.find("Opslaan"));
        let invoke: IUIAutomationInvokePattern = pattern(&save, UIA_InvokePatternId);
        self.panel.close();
        let log = &self.panel.log;
        wait_for("the window to go", || {
            log.lock().unwrap().is_closed.then_some(())
        });
        // SAFETY: the objects are alive, what they stand for is not.
        unsafe {
            is_gone(save.CurrentName());
            is_gone(invoke.Invoke());
            is_gone(root.CurrentName());
            let root = self.automation.ElementFromHandle(self.panel.window.hwnd());
            assert!(root.is_err());
        }
    }

    fn listen(&self) -> Ears {
        Ears::listen_to(&self.automation, &self.root())
    }

    fn stop_listening(&self) {
        // SAFETY: the client is alive.
        unsafe { self.automation.RemoveAllEventHandlers() }.unwrap();
    }
}

const fn activate(id: Id) -> Request {
    Request::Act(Action::Activate(id))
}

pub fn name(element: &IUIAutomationElement) -> String {
    // SAFETY: the element is alive.
    unsafe { element.CurrentName() }.unwrap().to_string()
}

fn pattern<T: Interface>(element: &IUIAutomationElement, id: UIA_PATTERN_ID) -> T {
    // SAFETY: the element is alive, and the type is the one this pattern
    // is used through: a wrong one fails.
    unsafe { element.GetCurrentPatternAs(id) }.unwrap()
}

fn is_gone<T>(result: Result<T>) {
    let code = result.err().map(|error| error.code());
    assert_eq!(code, Some(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)));
}

fn for_each_child(
    walker: &IUIAutomationTreeWalker,
    element: &IUIAutomationElement,
    depth: usize,
    visit: &mut impl FnMut(&IUIAutomationElement, usize),
) {
    // SAFETY: the elements are alive.
    let mut next = unsafe { walker.GetFirstChildElement(element) };
    while let Ok(child) = next {
        visit(&child, depth);
        for_each_child(walker, &child, depth + 1, visit);
        // SAFETY: as above.
        next = unsafe { walker.GetNextSiblingElement(&child) };
    }
}
