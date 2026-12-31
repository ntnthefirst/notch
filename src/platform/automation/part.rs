//! One element of the panel, for UI Automation.

use std::sync::Arc;

use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IRangeValueProvider, IRawElementProviderFragment,
    IRawElementProviderFragment_Impl, IRawElementProviderFragmentRoot, IRawElementProviderSimple,
    IRawElementProviderSimple_Impl, IScrollItemProvider, ISelectionItemProvider,
    ISelectionProvider, IToggleProvider, IValueProvider, NavigateDirection,
    NavigateDirection_FirstChild, NavigateDirection_LastChild, NavigateDirection_NextSibling,
    NavigateDirection_Parent, NavigateDirection_PreviousSibling, Polite, ProviderOptions,
    UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_HasKeyboardFocusPropertyId,
    UIA_HeadingLevelPropertyId, UIA_HelpTextPropertyId, UIA_IsContentElementPropertyId,
    UIA_IsControlElementPropertyId, UIA_IsEnabledPropertyId, UIA_IsKeyboardFocusablePropertyId,
    UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId, UIA_LiveSettingPropertyId,
    UIA_LocalizedControlTypePropertyId, UIA_NamePropertyId, UIA_PATTERN_ID, UIA_PROPERTY_ID,
    UIA_PositionInSetPropertyId, UIA_SizeOfSetPropertyId, UiaRect,
};
use windows::core::{IUnknown, IUnknownImpl, Result, VARIANT, implement};

use super::root::{OPTIONS, Root, none};
use super::shared::{Shared, refused};
use super::values;
use crate::accessibility::{Ask, Held, Key, Node, Pattern, Refusal, Tree};
use crate::ui::Role;

/// Knows which element it stands for and looks it up in the latest tree
/// at every call. When the element is no longer there, it says so.
#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IValueProvider,
    IRangeValueProvider,
    ISelectionItemProvider,
    ISelectionProvider,
    IScrollItemProvider
)]
pub(super) struct Part {
    pub(super) shared: Arc<Shared>,
    pub(super) key: Key,
}

impl Part {
    pub(super) fn new(shared: &Arc<Shared>, key: Key) -> Self {
        Self {
            shared: Arc::clone(shared),
            key,
        }
    }

    /// Hands `read` the element and the tree it is in now.
    pub(super) fn read<T>(&self, read: impl FnOnce(&Tree, usize, &Node) -> Result<T>) -> Result<T> {
        let tree = self.shared.tree()?;
        let found = tree.find(self.key);
        match found.and_then(|at| Some((at, tree.get(at)?))) {
            Some((at, node)) => read(&tree, at, node),
            None => Err(refused(Refusal::Gone)),
        }
    }

    pub(super) fn ask(&self, ask: Ask<'_>) -> Result<()> {
        self.shared.ask(self.key, ask)
    }
}

/// What a property of `node` is, or empty for one it does not have.
fn property(node: &Node, id: UIA_PROPERTY_ID) -> VARIANT {
    let number = |number: Option<u32>| {
        let number = number.and_then(|number| i32::try_from(number).ok());
        number.map_or_else(VARIANT::default, VARIANT::from)
    };
    let words = |words: &str| match words {
        "" => VARIANT::default(),
        words => words.into(),
    };
    match id {
        UIA_ControlTypePropertyId => values::control_type(node.control).0.into(),
        UIA_LocalizedControlTypePropertyId => words(node.kind),
        UIA_NamePropertyId => words(&node.name),
        UIA_HelpTextPropertyId => words(&node.help),
        UIA_AutomationIdPropertyId => format!("{:016x}", node.key.id.raw()).as_str().into(),
        UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
        UIA_IsEnabledPropertyId => node.enabled.into(),
        UIA_IsKeyboardFocusablePropertyId => node.focusable.into(),
        UIA_HasKeyboardFocusPropertyId => node.focused.into(),
        UIA_IsPasswordPropertyId => matches!(node.held, Held::Protected(_)).into(),
        UIA_IsOffscreenPropertyId => node.offscreen.into(),
        UIA_PositionInSetPropertyId => number(node.place.map(|(place, _)| place)),
        UIA_SizeOfSetPropertyId => number(node.place.map(|(_, size)| size)),
        UIA_HeadingLevelPropertyId if node.role == Role::Header => values::heading_level().into(),
        UIA_LiveSettingPropertyId if node.live => Polite.0.into(),
        _ => VARIANT::default(),
    }
}

impl IRawElementProviderSimple_Impl for Part_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(OPTIONS)
    }

    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        self.read(|_, _, node| {
            let mut patterns = Pattern::ALL.into_iter();
            let asked = patterns.find(|&pattern| values::pattern_id(pattern) == id);
            if asked.is_some_and(|pattern| node.patterns.has(pattern)) {
                Ok(self.to_object().into_interface())
            } else {
                none()
            }
        })
    }

    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        self.read(|_, _, node| Ok(property(node, id)))
    }

    /// Only the panel as a whole is a window.
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IRawElementProviderFragment_Impl for Part_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        self.read(|tree, at, node| {
            let next = match direction {
                NavigateDirection_Parent if node.parent.is_none() => {
                    return Ok(Root::new(&self.shared).into());
                }
                NavigateDirection_Parent => node.parent,
                NavigateDirection_NextSibling => tree.neighbour(at, true),
                NavigateDirection_PreviousSibling => tree.neighbour(at, false),
                NavigateDirection_FirstChild => node.children.first().copied(),
                NavigateDirection_LastChild => node.children.last().copied(),
                _ => None,
            };
            match next.and_then(|at| tree.get(at)) {
                Some(node) => Ok(Part::new(&self.shared, node.key).into()),
                None => none(),
            }
        })
    }

    /// The same for as long as the element exists, and still told when it
    /// is gone: it is how a client finds out which one went.
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        values::numbers(&values::runtime_id(self.key))
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        self.read(|_, _, node| Ok(values::rect(node.rect)))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        self.ask(Ask::Focus)
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root::new(&self.shared).into())
    }
}
