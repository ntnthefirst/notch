//! Tells the listeners of UI Automation what changed.

use std::sync::Arc;

use windows::Win32::UI::Accessibility::{
    IRawElementProviderSimple, StructureChangeType_ChildrenInvalidated,
    UIA_AutomationFocusChangedEventId, UIA_EVENT_ID, UIA_NamePropertyId, UIA_PROPERTY_ID,
    UIA_RangeValueValuePropertyId, UIA_SelectionItem_ElementSelectedEventId,
    UIA_ToggleToggleStatePropertyId, UIA_ValueValuePropertyId, UiaRaiseAutomationEvent,
    UiaRaiseAutomationPropertyChangedEvent, UiaRaiseStructureChangedEvent,
};
use windows::core::{Result, VARIANT};

use super::announce::Speaker;
use super::part::Part;
use super::root::Root;
use super::shared::Shared;
use crate::accessibility::{Change, Held, Key, Tree};

/// Tells one change that led to `tree`.
pub(super) fn tell(
    shared: &Arc<Shared>,
    tree: &Tree,
    change: &Change,
    speaker: Speaker,
) -> Result<()> {
    let of = |key: Option<Key>| -> IRawElementProviderSimple {
        match key {
            Some(key) => Part::new(shared, key).into(),
            None => Root::new(shared).into(),
        }
    };
    match change {
        Change::Structure(key) => restructured(&of(*key)),
        Change::Name(key) => {
            let name = match key {
                Some(key) => tree.node(*key).map_or("", |node| &node.name),
                None => tree.name(),
            };
            changed(&of(*key), UIA_NamePropertyId, &name.into())
        }
        Change::Value(key) => {
            let held = tree.node(*key).map_or(&Held::Nothing, |node| &node.held);
            match value(held) {
                Some((property, now)) => changed(&of(Some(*key)), property, &now),
                // A bar that no longer knows how far it is has no number
                // to tell.
                None => Ok(()),
            }
        }
        Change::Selected(key) => {
            happened(&of(Some(*key)), UIA_SelectionItem_ElementSelectedEventId)
        }
        Change::Focus(key) => happened(&of(Some(*key)), UIA_AutomationFocusChangedEventId),
        Change::Announce(words) => speaker.say(words, &of(None), &of(Some(Tree::NEWS))),
    }
}

/// The property a node has for what it holds, and what that is now.
fn value(held: &Held) -> Option<(UIA_PROPERTY_ID, VARIANT)> {
    match held {
        Held::Nothing => None,
        // The states of a toggle count from "off", which is zero.
        Held::Toggle(on) => Some((UIA_ToggleToggleStatePropertyId, i32::from(*on).into())),
        Held::Range { now, .. } => Some((UIA_RangeValueValuePropertyId, (*now).into())),
        Held::Text(text) => Some((UIA_ValueValuePropertyId, text.as_str().into())),
        Held::Protected(said) => Some((UIA_ValueValuePropertyId, (*said).into())),
    }
}

fn happened(element: &IRawElementProviderSimple, event: UIA_EVENT_ID) -> Result<()> {
    // SAFETY: the element is alive for the whole call.
    unsafe { UiaRaiseAutomationEvent(element, event) }
}

/// What it was before is left empty, which means that it is not known.
fn changed(
    element: &IRawElementProviderSimple,
    property: UIA_PROPERTY_ID,
    now: &VARIANT,
) -> Result<()> {
    // SAFETY: the element and both values live until the call returns, and
    // it takes none of them over.
    unsafe { UiaRaiseAutomationPropertyChangedEvent(element, property, &VARIANT::default(), now) }
}

fn restructured(element: &IRawElementProviderSimple) -> Result<()> {
    // SAFETY: the element is alive for the whole call. The id of a child is
    // only for the news that one child went, so there is none here.
    unsafe {
        UiaRaiseStructureChangedEvent(
            element,
            StructureChangeType_ChildrenInvalidated,
            std::ptr::null_mut(),
            0,
        )
    }
}
