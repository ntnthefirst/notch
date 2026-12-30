//! Having words said out loud.
//!
//! Since version 1709 Windows can be handed words to say
//! (`UiaRaiseNotificationEvent`). It is looked up while running, so the app
//! also starts on a system without it. There the words become the name of
//! a node of the tree that is marked as live, and the event says that its
//! name is news: the way that is documented for older systems.

use std::ffi::c_void;
use std::mem::transmute;

use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Accessibility::{
    IRawElementProviderSimple, NotificationKind, NotificationKind_Other, NotificationProcessing,
    NotificationProcessing_All, UIA_LiveRegionChangedEventId, UiaRaiseAutomationEvent,
};
use windows::core::{BSTR, HRESULT, Interface, Result, s, w};

use crate::accessibility::Voice;

/// Groups what the app announces, for a screen reader that has rules for
/// it. The same in every language.
const ACTIVITY: &str = "notch.announcement";

/// `UiaRaiseNotificationEvent` as `uiautomationcoreapi.h` declares it.
type RaiseNotification = unsafe extern "system" fn(
    provider: *mut c_void,
    kind: NotificationKind,
    processing: NotificationProcessing,
    words: *const u16,
    activity: *const u16,
) -> HRESULT;

/// The way announcements go out on this system.
#[derive(Clone, Copy)]
pub(super) struct Speaker(Option<RaiseNotification>);

impl Speaker {
    /// The best way this system has.
    pub(super) fn find() -> Self {
        // SAFETY: the name is a literal that ends in a zero. The library is
        // one the app is linked to, so it stays loaded.
        let Ok(library) = (unsafe { GetModuleHandleW(w!("uiautomationcore.dll")) }) else {
            return Self(None);
        };
        // SAFETY: the library is loaded and the name ends in a zero.
        let function = unsafe { GetProcAddress(library, s!("UiaRaiseNotificationEvent")) };
        Self(function.map(|function| {
            // SAFETY: the library exports this name with the signature of
            // `RaiseNotification`, where a BSTR is a pointer to its first
            // character. Both are pointers to a function.
            unsafe {
                transmute::<unsafe extern "system" fn() -> isize, RaiseNotification>(function)
            }
        }))
    }

    pub(super) const fn voice(self) -> Voice {
        match self.0 {
            Some(_) => Voice::Notification,
            None => Voice::LiveRegion,
        }
    }

    /// Has `words` said. `root` is the panel, `news` the node whose name
    /// they are on a system that can only say names.
    pub(super) fn say(
        self,
        words: &str,
        root: &IRawElementProviderSimple,
        news: &IRawElementProviderSimple,
    ) -> Result<()> {
        let Some(raise) = self.0 else {
            // SAFETY: the provider is alive for the whole call.
            return unsafe { UiaRaiseAutomationEvent(news, UIA_LiveRegionChangedEventId) };
        };
        let (words, activity) = (BSTR::from(words), BSTR::from(ACTIVITY));
        // SAFETY: the provider and both strings live until the call has
        // returned, and it takes none of them over.
        let result = unsafe {
            raise(
                root.as_raw(),
                NotificationKind_Other,
                NotificationProcessing_All,
                words.as_ptr(),
                activity.as_ptr(),
            )
        };
        result.ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_is_handed_the_words_when_it_can_say_them() {
        assert_eq!(Speaker::find().voice(), Voice::Notification);
        assert_eq!(Speaker(None).voice(), Voice::LiveRegion);
    }
}
