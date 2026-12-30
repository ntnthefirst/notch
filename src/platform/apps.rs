//! The installed apps, as the shell's apps folder lists them.
//!
//! The apps folder is what the Start menu shows under all apps: Start
//! menu shortcuts and packaged apps alike. Every entry has a display name
//! and a parsing name. The parsing name is the id an app is found by
//! again, and the id [`super::app_launch`] opens it with.
//!
//! [`list`] needs COM on the calling thread; see
//! [`super::com::Apartment`]. It takes well over a second for a couple of
//! hundred entries, so it belongs on a worker thread and its result is
//! worth keeping.

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::Result;

use crate::system::launcher::App;

/// Every entry of the apps folder, in the order Windows gives them.
/// Entries without a name or an id in valid text are left out here; the
/// rest of the cleaning is done by [`crate::system::launcher::Catalog`].
pub fn list() -> Result<Vec<App>> {
    // SAFETY: the folder id is a valid GUID and no token means this user.
    let folder: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }?;
    // SAFETY: `folder` is a live shell item, and no bind context is
    // needed to enumerate it.
    let entries: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }?;
    let mut apps = Vec::new();
    loop {
        let mut next = [None];
        // SAFETY: the slice has room for the one entry that is asked for.
        // The count is not needed: an entry that was not delivered stays
        // `None`.
        unsafe { entries.Next(&mut next, None) }?;
        let [Some(entry)] = next else {
            return Ok(apps);
        };
        let name = display_name(&entry, SIGDN_NORMALDISPLAY);
        let id = display_name(&entry, SIGDN_PARENTRELATIVEPARSING);
        if let (Some(name), Some(id)) = (name, id) {
            apps.push(App { name, id });
        }
    }
}

/// One of the names of a shell item. `None` when it has none in this
/// form, or one that is not valid text.
fn display_name(item: &IShellItem, form: SIGDN) -> Option<String> {
    // SAFETY: `item` is a live shell item.
    let raw = unsafe { item.GetDisplayName(form) }.ok()?;
    // SAFETY: on success `raw` points to a null-terminated string that we
    // own. It is copied here and freed just below, and not used after.
    let name = String::from_utf16(unsafe { raw.as_wide() }).ok();
    // SAFETY: the shell allocated `raw` with the COM task allocator and
    // hands ownership to the caller.
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    name
}
