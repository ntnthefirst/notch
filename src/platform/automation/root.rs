//! The panel as a whole: what UI Automation gets when it asks the window
//! what is in it.

use std::sync::Arc;

use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::UI::Accessibility::{
    IRawElementProviderFragment, IRawElementProviderFragment_Impl, IRawElementProviderFragmentRoot,
    IRawElementProviderFragmentRoot_Impl, IRawElementProviderSimple,
    IRawElementProviderSimple_Impl, NavigateDirection, NavigateDirection_FirstChild,
    NavigateDirection_LastChild, ProviderOptions, ProviderOptions_ProviderOwnsSetFocus,
    ProviderOptions_ServerSideProvider, ProviderOptions_UseComThreading,
    UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_IsContentElementPropertyId,
    UIA_IsControlElementPropertyId, UIA_IsOffscreenPropertyId, UIA_NamePropertyId, UIA_PATTERN_ID,
    UIA_PROPERTY_ID, UiaHostProviderFromHwnd, UiaRect,
};
use windows::core::{Error, IUnknown, IUnknownImpl, Result, VARIANT, implement};

use super::part::Part;
use super::shared::{Shared, refused};
use super::values;
use crate::accessibility::{Control, Refusal};
use crate::reveal::Target;

/// The name of the panel for test tools, the same in every language.
const AUTOMATION_ID: &str = "notch";

/// How all objects of the panel want to be called. They free UI
/// Automation from calling on the thread of the window, and they see to
/// the keyboard themselves: without the last one it would activate the
/// window first, which the panel does in its own way.
pub(super) const OPTIONS: ProviderOptions = ProviderOptions(
    ProviderOptions_ServerSideProvider.0
        | ProviderOptions_UseComThreading.0
        | ProviderOptions_ProviderOwnsSetFocus.0,
);

/// "There is none", which is not a failure.
pub(super) fn none<T>() -> Result<T> {
    Err(Error::empty())
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
pub(super) struct Root {
    shared: Arc<Shared>,
}

impl Root {
    pub(super) fn new(shared: &Arc<Shared>) -> Self {
        Self {
            shared: Arc::clone(shared),
        }
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(OPTIONS)
    }

    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        none()
    }

    /// Anything that is left empty here is filled in by Windows from the
    /// window itself.
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let tree = self.shared.tree()?;
        let shown = tree.shown() != Target::Hidden;
        Ok(match id {
            UIA_ControlTypePropertyId => values::control_type(Control::Pane).0.into(),
            UIA_NamePropertyId => tree.name().into(),
            UIA_AutomationIdPropertyId => AUTOMATION_ID.into(),
            // A panel that is hidden is passed over by whoever goes
            // through what is on the screen.
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => shown.into(),
            UIA_IsOffscreenPropertyId => (!shown).into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        // A window that is gone is no host.
        self.shared.tree()?;
        // SAFETY: the call checks the window itself.
        unsafe { UiaHostProviderFromHwnd(self.shared.window.hwnd()) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let tree = self.shared.tree()?;
        let child = match direction {
            NavigateDirection_FirstChild => tree.top().first(),
            NavigateDirection_LastChild => tree.top().last(),
            // What lies around the window is for Windows to say.
            _ => None,
        };
        match child.and_then(|&at| tree.get(at)) {
            Some(node) => Ok(Part::new(&self.shared, node.key).into()),
            None => none(),
        }
    }

    /// Windows makes one for the window.
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(values::rect(self.shared.tree()?.rect()))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    /// The keyboard goes to an element, not to the panel as a whole.
    fn SetFocus(&self) -> Result<()> {
        self.shared.tree()?;
        Err(refused(Refusal::Unsupported))
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_object().into_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let tree = self.shared.tree()?;
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        match tree.at(x, y).and_then(|at| tree.get(at)) {
            Some(node) => Ok(Part::new(&self.shared, node.key).into()),
            None if tree.rect().contains(x, y) => Ok(self.to_object().into_interface()),
            None => none(),
        }
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let tree = self.shared.tree()?;
        match tree.focus().and_then(|at| tree.get(at)) {
            Some(node) => Ok(Part::new(&self.shared, node.key).into()),
            None => none(),
        }
    }
}
