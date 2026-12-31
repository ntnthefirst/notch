//! What can be done with an element: each control pattern of UI Automation
//! as the request it stands for.

use windows::Win32::Foundation::{BOOL, E_INVALIDARG};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::UI::Accessibility::{
    IInvokeProvider_Impl, IRangeValueProvider_Impl, IRawElementProviderSimple,
    IScrollItemProvider_Impl, ISelectionItemProvider_Impl, ISelectionProvider_Impl,
    IToggleProvider_Impl, IValueProvider_Impl, ToggleState, ToggleState_Off, ToggleState_On,
};
use windows::core::{BSTR, PCWSTR, Result};

use super::part::{Part, Part_Impl};
use super::root::none;
use super::shared::refused;
use super::values;
use crate::accessibility::{Ask, Held, Node, Pattern, Refusal, Tree};
use crate::ui::interaction::stride;

/// The error for a call on a pattern the element does not have. A client
/// that asks for patterns the proper way never gets there.
fn unsupported<T>() -> Result<T> {
    Err(refused(Refusal::Unsupported))
}

impl IInvokeProvider_Impl for Part_Impl {
    fn Invoke(&self) -> Result<()> {
        self.ask(Ask::Press)
    }
}

impl IToggleProvider_Impl for Part_Impl {
    fn Toggle(&self) -> Result<()> {
        self.ask(Ask::Toggle)
    }

    fn ToggleState(&self) -> Result<ToggleState> {
        self.read(|_, _, node| match node.held {
            Held::Toggle(true) => Ok(ToggleState_On),
            Held::Toggle(false) => Ok(ToggleState_Off),
            _ => unsupported(),
        })
    }
}

impl IValueProvider_Impl for Part_Impl {
    fn SetValue(&self, value: &PCWSTR) -> Result<()> {
        if value.is_null() {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: the caller hands over a text that ends in a zero, as the
        // interface asks for, and keeps it until the call returns.
        let text = unsafe { value.to_string() }.map_err(|_| E_INVALIDARG)?;
        self.ask(Ask::Write(&text))
    }

    fn Value(&self) -> Result<BSTR> {
        self.read(|_, _, node| match &node.held {
            Held::Text(text) => Ok(text.as_str().into()),
            Held::Protected(said) => Ok((*said).into()),
            _ => unsupported(),
        })
    }

    fn IsReadOnly(&self) -> Result<BOOL> {
        self.read(|_, _, node| Ok(node.is_read_only().into()))
    }
}

/// The number a node holds with its ends and its step.
struct Number {
    now: f64,
    min: f64,
    max: f64,
    /// How far one press of a key moves it.
    stride: f64,
}

impl Part {
    fn number(&self) -> Result<Number> {
        self.read(|_, _, node| match node.held {
            Held::Range {
                now,
                min,
                max,
                step,
            } => Ok(Number {
                now,
                min,
                max,
                stride: stride(min as f32, max as f32, step as f32).into(),
            }),
            _ => unsupported(),
        })
    }
}

impl IRangeValueProvider_Impl for Part_Impl {
    fn SetValue(&self, value: f64) -> Result<()> {
        self.ask(Ask::Set(value))
    }

    fn Value(&self) -> Result<f64> {
        Ok(self.number()?.now)
    }

    fn IsReadOnly(&self) -> Result<BOOL> {
        self.read(|_, _, node| Ok(node.is_read_only().into()))
    }

    fn Maximum(&self) -> Result<f64> {
        Ok(self.number()?.max)
    }

    fn Minimum(&self) -> Result<f64> {
        Ok(self.number()?.min)
    }

    /// No key moves a slider further than the arrows do.
    fn LargeChange(&self) -> Result<f64> {
        Ok(self.number()?.stride)
    }

    fn SmallChange(&self) -> Result<f64> {
        Ok(self.number()?.stride)
    }
}

/// The chosen nodes among `children`.
fn chosen<'a>(tree: &'a Tree, children: &'a [usize]) -> impl Iterator<Item = &'a Node> {
    let nodes = children.iter().filter_map(|&at| tree.get(at));
    nodes.filter(|node| node.selected)
}

impl ISelectionItemProvider_Impl for Part_Impl {
    fn Select(&self) -> Result<()> {
        self.ask(Ask::Choose)
    }

    /// The same as choosing it, unless something else is chosen: a click
    /// would then take its place instead of joining it.
    fn AddToSelection(&self) -> Result<()> {
        let taken = self.read(|tree, at, node| {
            Ok(!node.selected && chosen(tree, tree.siblings(at)).next().is_some())
        })?;
        if taken {
            return unsupported();
        }
        self.ask(Ask::Choose)
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        self.read(
            |_, _, node| {
                if node.selected { unsupported() } else { Ok(()) }
            },
        )
    }

    fn IsSelected(&self) -> Result<BOOL> {
        self.read(|_, _, node| Ok(node.selected.into()))
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        self.read(|tree, _, node| {
            let parent = node.parent.and_then(|parent| tree.get(parent));
            match parent.filter(|parent| parent.patterns.has(Pattern::Selection)) {
                Some(parent) => Ok(Part::new(&self.shared, parent.key).into()),
                None => none(),
            }
        })
    }
}

impl ISelectionProvider_Impl for Part_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        self.read(|tree, _, node| {
            let parts: Vec<IRawElementProviderSimple> = chosen(tree, &node.children)
                .map(|node| Part::new(&self.shared, node.key).into())
                .collect();
            values::elements(&parts)
        })
    }

    /// The kit does not say whether more can be chosen, only what is.
    fn CanSelectMultiple(&self) -> Result<BOOL> {
        self.read(|tree, _, node| Ok((chosen(tree, &node.children).count() > 1).into()))
    }

    fn IsSelectionRequired(&self) -> Result<BOOL> {
        self.read(|_, _, node| Ok((node.role == crate::ui::Role::TabList).into()))
    }
}

impl IScrollItemProvider_Impl for Part_Impl {
    fn ScrollIntoView(&self) -> Result<()> {
        self.ask(Ask::Show)
    }
}
