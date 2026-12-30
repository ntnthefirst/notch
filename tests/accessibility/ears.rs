//! What the screen reader is told while it listens to the panel.

use std::sync::{Arc, Mutex};

use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomation5, IUIAutomationElement, IUIAutomationNotificationEventHandler,
    IUIAutomationNotificationEventHandler_Impl, IUIAutomationPropertyChangedEventHandler,
    IUIAutomationPropertyChangedEventHandler_Impl, IUIAutomationStructureChangedEventHandler,
    IUIAutomationStructureChangedEventHandler_Impl, NotificationKind, NotificationProcessing,
    StructureChangeType, TreeScope_Subtree, UIA_NamePropertyId, UIA_PROPERTY_ID,
    UIA_ToggleToggleStatePropertyId,
};
use windows::core::{BSTR, Interface, Result, VARIANT, implement};

use crate::reader::name;
use crate::wait_for;

/// One event, with the name of the element it came from.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Property(UIA_PROPERTY_ID, String),
    Restructured(String),
    Said(String),
}

/// Remembers every event it is told.
#[implement(
    IUIAutomationPropertyChangedEventHandler,
    IUIAutomationStructureChangedEventHandler,
    IUIAutomationNotificationEventHandler
)]
#[derive(Clone, Default)]
pub struct Ears(Arc<Mutex<Vec<Heard>>>);

impl Ears {
    /// Listens to the panel and what is in it, and to nothing else.
    pub fn listen_to(automation: &IUIAutomation, panel: &IUIAutomationElement) -> Self {
        let ears = Self::default();
        let scope = TreeScope_Subtree;
        let automation: IUIAutomation5 = automation.cast().unwrap();
        let properties: IUIAutomationPropertyChangedEventHandler = ears.clone().into();
        let structure: IUIAutomationStructureChangedEventHandler = ears.clone().into();
        let words: IUIAutomationNotificationEventHandler = ears.clone().into();
        // SAFETY: all objects are alive, and the handlers can be called on
        // any thread.
        unsafe {
            automation
                .AddPropertyChangedEventHandlerNativeArray(
                    panel,
                    scope,
                    None,
                    &properties,
                    &[UIA_NamePropertyId, UIA_ToggleToggleStatePropertyId],
                )
                .unwrap();
            automation
                .AddStructureChangedEventHandler(panel, scope, None, &structure)
                .unwrap();
            automation
                .AddNotificationEventHandler(panel, scope, None, &words)
                .unwrap();
        }
        ears
    }

    pub fn hear(&self, wanted: &Heard) {
        wait_for("an event", || {
            let heard = self.0.lock().unwrap();
            heard.contains(wanted).then_some(())
        });
    }

    fn keep(&self, heard: Heard) -> Result<()> {
        self.0.lock().unwrap().push(heard);
        Ok(())
    }
}

fn sender_name(sender: Option<&IUIAutomationElement>) -> String {
    sender.map(name).unwrap_or_default()
}

impl IUIAutomationPropertyChangedEventHandler_Impl for Ears_Impl {
    fn HandlePropertyChangedEvent(
        &self,
        sender: Option<&IUIAutomationElement>,
        property: UIA_PROPERTY_ID,
        _: &VARIANT,
    ) -> Result<()> {
        self.keep(Heard::Property(property, sender_name(sender)))
    }
}

impl IUIAutomationStructureChangedEventHandler_Impl for Ears_Impl {
    fn HandleStructureChangedEvent(
        &self,
        sender: Option<&IUIAutomationElement>,
        _: StructureChangeType,
        _: *const SAFEARRAY,
    ) -> Result<()> {
        self.keep(Heard::Restructured(sender_name(sender)))
    }
}

impl IUIAutomationNotificationEventHandler_Impl for Ears_Impl {
    fn HandleNotificationEvent(
        &self,
        _: Option<&IUIAutomationElement>,
        _: NotificationKind,
        _: NotificationProcessing,
        words: &BSTR,
        _: &BSTR,
    ) -> Result<()> {
        self.keep(Heard::Said(words.to_string()))
    }
}
