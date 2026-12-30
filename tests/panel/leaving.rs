//! The order in which the panel lets go of things on its way out.

use std::cell::Cell;
use std::rc::Rc;

use notch::geometry::Point;
use notch::panel::Drops;
use notch::platform::window;
use notch::reveal::Mode;
use notch::shelf::payload::{Feedback, Offer, Payload};
use notch::shelf::targets::Action;
use windows::Win32::System::Com::{
    APTTYPE, APTTYPEQUALIFIER, APTTYPEQUALIFIER_IMPLICIT_MTA, CoGetApartmentType,
};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

use crate::support::{hwnd, on_a_hidden_desktop, rig};

/// Whether this thread takes part in COM itself, and does not merely count
/// as free-threaded because other threads of the process are.
fn thread_is_in_com() -> bool {
    let mut kind = APTTYPE::default();
    let mut qualifier = APTTYPEQUALIFIER::default();
    // SAFETY: both pointers are valid for a write during the call.
    let known = unsafe { CoGetApartmentType(&mut kind, &mut qualifier) };
    known.is_ok() && qualifier != APTTYPEQUALIFIER_IMPLICIT_MTA
}

/// Takes drops until the window is gone: the window holds on to whoever
/// answers its messages, and that one holds on to this. On its way out it
/// writes down whether the thread was still in COM.
struct LastOut(Rc<Cell<Option<bool>>>);

impl Drop for LastOut {
    fn drop(&mut self) {
        self.0.set(Some(thread_is_in_com()));
    }
}

impl Drops for LastOut {
    fn hover(&self, _: &Offer, _: Point) -> Feedback {
        Feedback::None
    }

    fn left(&self) {}

    fn dropped(&self, _: Payload, _: Point) -> Feedback {
        Feedback::None
    }

    fn takes_files(&self) -> bool {
        false
    }

    fn handed(&self, _: Action) {}
}

#[test]
fn a_window_that_took_drops_is_gone_before_its_thread_leaves_com() {
    on_a_hidden_desktop(|| {
        assert!(!thread_is_in_com());
        let rig = rig(Mode::AutoHide, "leaving");
        let in_com_at_the_end = Rc::new(Cell::new(None));
        let taker = Rc::new(LastOut(Rc::clone(&in_com_at_the_end)));
        rig.panel.accept_drops(taker).unwrap();
        drop(rig);
        assert_eq!(in_com_at_the_end.get(), Some(true));
        assert!(!thread_is_in_com());
    });
}

#[test]
fn a_window_that_is_closed_is_gone_before_its_thread_leaves_com() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "closing");
        let taker = LastOut(Rc::default());
        rig.panel.accept_drops(Rc::new(taker)).unwrap();
        window::ask_to_close(rig.panel.id()).unwrap();
        assert_eq!(window::pump(), Some(0));
        // SAFETY: the call only looks the number up.
        assert!(!unsafe { IsWindow(hwnd(rig.panel.id())) }.as_bool());
        assert!(thread_is_in_com());
        drop(rig);
        assert!(!thread_is_in_com());
    });
}
