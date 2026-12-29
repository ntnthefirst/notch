//! What is selected in an Explorer window, through the shell windows
//! object that Explorer offers to other programs.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CoCreateInstance, CoTaskMemFree, IDispatch, IServiceProvider,
};
use windows::Win32::UI::Shell::{
    IShellBrowser, IShellItem, IShellItemArray, IShellView, IShellWindows, SID_STopLevelBrowser,
    SIGDN_FILESYSPATH, SVGIO_SELECTION, ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, IsWindowVisible};
use windows::core::{Interface, Result, VARIANT};

/// The files and folders selected in the Explorer window `window`, in the
/// order Explorer gives them and at most `most` of them. Empty when
/// nothing is selected and when the window is not a folder window of
/// Explorer. Selected things that are not on a disk, such as an entry of
/// the control panel, are left out.
///
/// Reads only, and only when called. Needs COM on the calling thread; see
/// [`crate::platform::com::Apartment`]. Every question goes to Explorer,
/// another process, so this belongs on a worker thread.
pub fn selected_files(window: HWND, most: usize) -> Result<Vec<PathBuf>> {
    // SAFETY: the class id is that of the shell windows object, which is
    // not aggregated.
    let windows: IShellWindows =
        unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }?;
    // SAFETY: `windows` is a live COM object.
    let count = unsafe { windows.Count() }?;
    for index in 0..count {
        // A window that closed since the count leaves a gap.
        // SAFETY: `windows` is a live COM object and the index a number.
        let Ok(entry) = (unsafe { windows.Item(&VARIANT::from(index)) }) else {
            continue;
        };
        if let Some(view) = view_in(&entry, window) {
            return selection(&view, most);
        }
    }
    Ok(Vec::new())
}

/// The folder view that `entry` shows, if it is the one on screen in
/// `window`. An Explorer window with tabs has an entry for each tab, all
/// in the same window; only the tab in front has a view that is visible.
fn view_in(entry: &IDispatch, window: HWND) -> Option<IShellView> {
    let services: IServiceProvider = entry.cast().ok()?;
    // SAFETY: `services` is a live COM object and the service id is valid.
    let browser: IShellBrowser = unsafe { services.QueryService(&SID_STopLevelBrowser) }.ok()?;
    // SAFETY: `browser` is a live COM object.
    let frame = unsafe { browser.GetWindow() }.ok()?;
    // SAFETY: the call has no preconditions; a window that is gone gives
    // no ancestor.
    if unsafe { GetAncestor(frame, GA_ROOT) } != window {
        return None;
    }
    // SAFETY: `browser` is a live COM object.
    let view = unsafe { browser.QueryActiveShellView() }.ok()?;
    // SAFETY: `view` is a live COM object.
    let pane = unsafe { view.GetWindow() }.ok()?;
    // SAFETY: the call has no preconditions.
    unsafe { IsWindowVisible(pane) }.as_bool().then_some(view)
}

fn selection(view: &IShellView, most: usize) -> Result<Vec<PathBuf>> {
    // A view with nothing selected has no selection object to give.
    // SAFETY: `view` is a live COM object.
    let Ok(selected) = (unsafe { view.GetItemObject::<IShellItemArray>(SVGIO_SELECTION) }) else {
        return Ok(Vec::new());
    };
    // SAFETY: `selected` is a live COM object.
    let count = unsafe { selected.GetCount() }?;
    let mut files = Vec::new();
    for index in 0..count {
        if files.len() >= most {
            break;
        }
        // SAFETY: `selected` is a live COM object and the index is below
        // its count.
        if let Some(path) = unsafe { selected.GetItemAt(index) }
            .ok()
            .and_then(file_path)
        {
            files.push(path);
        }
    }
    Ok(files)
}

/// Where a shell item is on disk; `None` for one that is not.
fn file_path(item: IShellItem) -> Option<PathBuf> {
    // SAFETY: `item` is a live shell item.
    let raw = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    // SAFETY: on success `raw` points to a null-terminated string that we
    // own. It is copied here and freed just below, and not used after.
    let path = PathBuf::from(OsString::from_wide(unsafe { raw.as_wide() }));
    // SAFETY: the shell allocated `raw` with the COM task allocator and
    // hands ownership to the caller.
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::com::{Apartment, Threading};

    // This test only reads, and nothing it reads ends up in a message.

    #[test]
    fn a_window_that_is_not_explorer_has_no_selection() {
        let _com = Apartment::enter(Threading::Single).unwrap();
        // No window has the null handle, so this walks every Explorer
        // window there is and matches none. A session without a shell to
        // ask is fine too.
        if let Ok(files) = selected_files(HWND::default(), usize::MAX) {
            assert!(files.is_empty());
        }
    }
}
