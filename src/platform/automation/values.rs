//! The numbers UI Automation has for what the tree says in words, and the
//! forms it takes lists in.

use windows::Win32::Foundation::E_OUTOFMEMORY;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARENUM, VT_I4, VT_UNKNOWN};
use windows::Win32::UI::Accessibility::{
    HeadingLevel_None, IRawElementProviderSimple, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID,
    UIA_EditControlTypeId, UIA_GroupControlTypeId, UIA_ImageControlTypeId, UIA_InvokePatternId,
    UIA_ListControlTypeId, UIA_ListItemControlTypeId, UIA_PATTERN_ID, UIA_PaneControlTypeId,
    UIA_ProgressBarControlTypeId, UIA_RangeValuePatternId, UIA_ScrollItemPatternId,
    UIA_SelectionItemPatternId, UIA_SelectionPatternId, UIA_SliderControlTypeId,
    UIA_TabControlTypeId, UIA_TabItemControlTypeId, UIA_TextControlTypeId, UIA_TogglePatternId,
    UIA_ToolTipControlTypeId, UIA_ValuePatternId, UiaAppendRuntimeId, UiaRect,
};
use windows::core::{Interface, Result};

use crate::accessibility::{Control, Key, Pattern, PixelRect};
use crate::theme::accessibility::HEADING_LEVEL;

pub(super) const fn control_type(control: Control) -> UIA_CONTROLTYPE_ID {
    match control {
        Control::Pane => UIA_PaneControlTypeId,
        Control::Text => UIA_TextControlTypeId,
        Control::Image => UIA_ImageControlTypeId,
        Control::Group => UIA_GroupControlTypeId,
        Control::Button => UIA_ButtonControlTypeId,
        Control::Slider => UIA_SliderControlTypeId,
        Control::TabItem => UIA_TabItemControlTypeId,
        Control::Tab => UIA_TabControlTypeId,
        Control::List => UIA_ListControlTypeId,
        Control::ListItem => UIA_ListItemControlTypeId,
        Control::ProgressBar => UIA_ProgressBarControlTypeId,
        Control::Edit => UIA_EditControlTypeId,
        Control::ToolTip => UIA_ToolTipControlTypeId,
    }
}

pub(super) const fn pattern_id(pattern: Pattern) -> UIA_PATTERN_ID {
    match pattern {
        Pattern::Invoke => UIA_InvokePatternId,
        Pattern::Toggle => UIA_TogglePatternId,
        Pattern::Value => UIA_ValuePatternId,
        Pattern::RangeValue => UIA_RangeValuePatternId,
        Pattern::SelectionItem => UIA_SelectionItemPatternId,
        Pattern::Selection => UIA_SelectionPatternId,
        Pattern::ScrollItem => UIA_ScrollItemPatternId,
    }
}

/// The level of the header of a section, counted on from "no heading".
pub(super) const fn heading_level() -> i32 {
    HeadingLevel_None.0 + HEADING_LEVEL as i32
}

pub(super) fn rect(rect: PixelRect) -> UiaRect {
    UiaRect {
        left: rect.left.into(),
        top: rect.top.into(),
        width: rect.width.into(),
        height: rect.height.into(),
    }
}

/// What UI Automation tells the node with this key from others by. The
/// first number stands for the window, which it fills in itself.
pub(super) const fn runtime_id(key: Key) -> [i32; 4] {
    let [high, low, nth] = key.numbers();
    [UiaAppendRuntimeId as i32, high, low, nth]
}

/// A list of numbers, which whoever gets it destroys.
pub(super) fn numbers(numbers: &[i32]) -> Result<*mut SAFEARRAY> {
    let array = Array::new(VT_I4, numbers.len())?;
    for (at, number) in numbers.iter().enumerate() {
        // SAFETY: the array holds 32-bit numbers and copies the one that
        // is pointed at. The call itself checks the index.
        unsafe { SafeArrayPutElement(array.0, &(at as i32), (&raw const *number).cast()) }?;
    }
    Ok(array.hand_over())
}

/// A list of elements, which whoever gets it destroys.
pub(super) fn elements(elements: &[IRawElementProviderSimple]) -> Result<*mut SAFEARRAY> {
    let array = Array::new(VT_UNKNOWN, elements.len())?;
    for (at, element) in elements.iter().enumerate() {
        // SAFETY: the array holds COM pointers and takes the pointer
        // itself, not where it is kept. It adds a reference of its own.
        unsafe { SafeArrayPutElement(array.0, &(at as i32), element.as_raw()) }?;
    }
    Ok(array.hand_over())
}

/// An array that is destroyed unless it is handed over.
struct Array(*mut SAFEARRAY);

impl Array {
    fn new(kind: VARENUM, len: usize) -> Result<Self> {
        let len = u32::try_from(len).map_err(|_| E_OUTOFMEMORY)?;
        // SAFETY: the call takes plain numbers and returns null when it
        // fails.
        let array = unsafe { SafeArrayCreateVector(kind, 0, len) };
        if array.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        Ok(Self(array))
    }

    fn hand_over(self) -> *mut SAFEARRAY {
        let array = self.0;
        std::mem::forget(self);
        array
    }
}

impl Drop for Array {
    fn drop(&mut self) {
        // SAFETY: the array is ours and was not handed over. Destroying it
        // cannot fail, as nothing has it locked.
        let _ = unsafe { SafeArrayDestroy(self.0) };
    }
}
