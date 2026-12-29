//! Opening an app by its app user model id, through the shell.
//!
//! The id is first resolved to an item in the apps folder of the shell,
//! which starts nothing and tells whether there is an app to open at all.
//! Opening that item is what a click in the Start menu does, for packaged
//! apps and plain programs alike.

use std::ffi::c_void;
use std::ptr;

use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_IDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SHParseDisplayName,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::HSTRING;

use crate::notifications::launch::{OpenError, shell_name};

/// An installed app, found and ready to be opened.
pub struct Launchable {
    /// The shell's own name for the app. Owned, freed when dropped.
    item: *mut ITEMIDLIST,
}

/// Finds the app with this id. Shows nothing and starts nothing. The
/// calling thread must have entered COM, see [`super::com::Apartment`].
/// The first call can take a second while the shell lists the apps, so
/// keep it off the thread that owns the window.
pub fn resolve(app_id: &str) -> Result<Launchable, OpenError> {
    let name = HSTRING::from(shell_name(app_id).ok_or(OpenError::NotFound)?);
    let mut item: *mut ITEMIDLIST = ptr::null_mut();
    // SAFETY: `name` is a null-terminated string that outlives the call,
    // no bind context is a valid argument, and `item` is valid for the
    // write. On success the caller owns what `item` points to.
    let parsed = unsafe { SHParseDisplayName(&name, None::<&IBindCtx>, &mut item, 0, None) };
    if parsed.is_err() || item.is_null() {
        return Err(OpenError::NotFound);
    }
    Ok(Launchable { item })
}

impl Launchable {
    /// Opens the app, or brings it in front when it already runs and
    /// allows one instance only. Waits until Windows has started it, so
    /// keep it off the thread that owns the window.
    ///
    /// Call this only in answer to a click by the user. No test calls it.
    pub fn open(&self) -> Result<(), OpenError> {
        let mut request = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            // No dialog on failure: the failure is a value for the caller.
            // Not asynchronous, so it also works from a thread that ends
            // right after.
            fMask: SEE_MASK_IDLIST | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpIDList: self.item.cast::<c_void>(),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: `request` is fully initialised with its own size, and
        // the item it points to lives as long as `self`.
        unsafe { ShellExecuteExW(&mut request) }.map_err(|error| OpenError::Failed(error.code().0))
    }
}

impl Drop for Launchable {
    fn drop(&mut self) {
        // SAFETY: the shell allocated the item with the COM task
        // allocator and handed ownership to `resolve`. It is freed only
        // here.
        unsafe { CoTaskMemFree(Some(self.item.cast::<c_void>())) };
    }
}

/// Opens the app a notification came from. Call this only in answer to a
/// click by the user, on a thread that has entered COM. No test calls it.
pub fn open_app(app_id: &str) -> Result<(), OpenError> {
    resolve(app_id)?.open()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::com::{Apartment, Threading};

    /// Only resolves, which starts nothing. Tolerant about which apps
    /// this PC has: the one check is that an app that does not exist is
    /// not found.
    #[test]
    fn resolving_finds_no_app_that_is_not_installed() {
        let _com = Apartment::enter(Threading::Single).unwrap();
        assert!(matches!(
            resolve("Notch.UnitTest.NoSuchApp"),
            Err(OpenError::NotFound)
        ));
        assert!(matches!(resolve(""), Err(OpenError::NotFound)));
        assert!(matches!(resolve(r"..\cmd.exe"), Err(OpenError::NotFound)));

        // File Explorer is listed under this id on the Windows versions
        // this was written on.
        let explorer = resolve("Microsoft.Windows.Explorer").is_ok();
        println!("app launch: File Explorer found by its id: {explorer}");
    }
}
