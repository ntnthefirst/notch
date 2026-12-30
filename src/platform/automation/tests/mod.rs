//! The objects of the panel, called the way UI Automation calls them:
//! through their COM interfaces, without a window.
//!
//! Nothing here raises an event. A program that listens to the whole
//! desktop could hear it; the end-to-end test does that on a desktop of
//! its own.

mod parts;
mod patterns;
mod stale;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{
    SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound,
};
use windows::Win32::UI::Accessibility::{
    IRawElementProviderFragment, IRawElementProviderFragmentRoot, IRawElementProviderSimple,
    NavigateDirection, UIA_NamePropertyId, UIA_PROPERTY_ID,
};
use windows::core::{BSTR, HRESULT, Interface, Result, VARIANT};

use super::part::Part;
use super::root::Root;
use super::shared::Shared;
use super::values::runtime_id;
use crate::accessibility::testing::{open, page};
use crate::accessibility::{Key, Request, Tree};
use crate::platform::window::WindowId;

/// The objects of a panel that shows a tree, and how often its window was
/// woken.
struct Stage {
    shared: Arc<Shared>,
    woken: Arc<AtomicUsize>,
}

impl Stage {
    fn new(tree: Tree) -> Self {
        let woken = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&woken);
        let wake = move || {
            counter.fetch_add(1, Ordering::Relaxed);
        };
        // No window has this number.
        let shared = Shared::new(WindowId::from_raw(0), Box::new(wake));
        shared.set_tree(Arc::new(tree));
        Self { shared, woken }
    }

    /// The page with one of everything.
    fn page() -> Self {
        Self::new(open(&page()))
    }

    fn root(&self) -> IRawElementProviderFragmentRoot {
        Root::new(&self.shared).into()
    }

    fn part(&self, key: Key) -> IRawElementProviderFragment {
        Part::new(&self.shared, key).into()
    }

    /// The same object by the interface of one of its patterns.
    fn as_pattern<T: Interface>(&self, key: Key) -> T {
        self.part(key).cast().unwrap()
    }

    fn requests(&self) -> Vec<Request> {
        self.shared.take_requests()
    }

    fn woken(&self) -> usize {
        self.woken.load(Ordering::Relaxed)
    }
}

fn property(element: &impl Interface, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
    let element: IRawElementProviderSimple = element.cast()?;
    // SAFETY: the element is alive and any number may be asked for.
    unsafe { element.GetPropertyValue(id) }
}

/// A property that holds text; empty when the element does not have it.
fn text(element: &impl Interface, id: UIA_PROPERTY_ID) -> String {
    let value = property(element, id).unwrap();
    BSTR::try_from(&value).unwrap_or_default().to_string()
}

fn name(element: &impl Interface) -> String {
    text(element, UIA_NamePropertyId)
}

/// The number a property holds, or `None` when it is empty.
fn number(element: &impl Interface, id: UIA_PROPERTY_ID) -> Option<i32> {
    let value = property(element, id).unwrap();
    (!value.is_empty()).then(|| i32::try_from(&value).unwrap())
}

fn flag(element: &impl Interface, id: UIA_PROPERTY_ID) -> Option<bool> {
    let value = property(element, id).unwrap();
    (!value.is_empty()).then(|| bool::try_from(&value).unwrap())
}

/// The way UI Automation asks for a neighbour: "none" is a success with
/// nothing in it.
fn go(
    from: &IRawElementProviderFragment,
    direction: NavigateDirection,
) -> Option<IRawElementProviderFragment> {
    // SAFETY: the element is alive and any direction may be asked for.
    match unsafe { from.Navigate(direction) } {
        Ok(element) => Some(element),
        Err(error) => {
            assert_eq!(error.code(), HRESULT(0));
            None
        }
    }
}

/// The numbers of an array, which is destroyed. Null is `None`.
fn take_numbers(array: *mut SAFEARRAY) -> Option<Vec<i32>> {
    if array.is_null() {
        return None;
    }
    // SAFETY: the array is ours, holds 32-bit numbers and is read within
    // its own bounds.
    unsafe {
        let ends = SafeArrayGetLBound(array, 1).unwrap()..=SafeArrayGetUBound(array, 1).unwrap();
        let read = |at: i32| {
            let mut number = 0_i32;
            SafeArrayGetElement(array, &at, (&raw mut number).cast()).unwrap();
            number
        };
        let numbers = ends.map(read).collect();
        SafeArrayDestroy(array).unwrap();
        Some(numbers)
    }
}

/// What UI Automation tells an element from others by.
fn identity(element: &IRawElementProviderFragment) -> Option<Vec<i32>> {
    // SAFETY: the element is alive.
    take_numbers(unsafe { element.GetRuntimeId() }.unwrap())
}

fn is(element: Option<IRawElementProviderFragment>, key: Key) -> bool {
    element.is_some_and(|element| identity(&element) == Some(runtime_id(key).to_vec()))
}
