//! The windows that are open on the desktop, and bringing one in front.
//!
//! Listing only looks. Bringing a window in front changes what the user
//! sees, so [`bring_to_front`] is for the click on "return to call" and
//! for nothing else.

use std::collections::HashMap;
use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextW, IsIconic, IsWindow, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};
use windows::core::PWSTR;

use super::window_facts::process_of;
use crate::calls::{OpenWindow, WindowId};
use crate::theme::calls as limits;

/// A class name is at most 256 characters.
const CLASS_UNITS: usize = 257;
/// Room for the longest path Windows hands out for a program.
const PATH_UNITS: usize = 1_024;

/// Every visible top-level window, front to back. A minimised window
/// counts as visible; one that was hidden to the tray does not.
pub fn visible() -> Vec<OpenWindow> {
    let mut programs: HashMap<u32, String> = HashMap::new();
    handles()
        .into_iter()
        // SAFETY: the call accepts any value and reports a handle that is
        // no longer a window as not visible.
        .filter(|handle| unsafe { IsWindowVisible(*handle) }.as_bool())
        .filter_map(|handle| {
            // Every window has a class. No class means the window went
            // away since it was listed.
            let class = class(handle);
            if class.is_empty() {
                return None;
            }
            // A window that went away while the list was made has no
            // process; zero is the one id no program has.
            let process_id = process_of(handle).unwrap_or(0);
            let process = programs
                .entry(process_id)
                .or_insert_with(|| program_name(process_id).unwrap_or_default());
            Some(OpenWindow {
                id: WindowId(handle.0 as isize),
                process: process.clone(),
                title: title(handle),
                class,
            })
        })
        .collect()
}

/// Whether a process shows a window of this class.
pub fn shows(process: u32, window_class: &str) -> bool {
    handles().into_iter().any(|handle| {
        // SAFETY: the call accepts any value and reports a handle that is
        // no longer a window as not visible.
        let visible = unsafe { IsWindowVisible(handle) }.as_bool();
        visible && process_of(handle) == Some(process) && class(handle) == window_class
    })
}

fn handles() -> Vec<HWND> {
    let mut handles: Vec<HWND> = Vec::new();
    let list: *mut Vec<HWND> = &mut handles;
    // SAFETY: `collect` gets `list` back while this call runs, and only
    // then; `handles` is alive and untouched by anything else until the
    // call returns.
    let outcome = unsafe { EnumWindows(Some(collect), LPARAM(list as isize)) };
    // Stopping at the limit is reported as a failure; what was collected
    // until then is still good.
    let _ = outcome;
    handles
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the pointer `handles` passed to EnumWindows, which
    // is still running, so it points to a live vector nobody else uses.
    let handles = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
    handles.push(window);
    BOOL::from(handles.len() < limits::WINDOWS_MAX)
}

/// The file name of the program behind a process. `None` when Windows
/// does not let this app look, as for a protected process.
pub(super) fn program_name(process_id: u32) -> Option<String> {
    // SAFETY: the call has no preconditions; it fails for a process that
    // is gone or out of reach.
    let handle =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;
    // SAFETY: the handle was just returned to us and nothing else owns it.
    program_of(&unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

/// The file name of the program a process runs, from a handle that may
/// ask about it.
pub(super) fn program_of(process: &OwnedHandle) -> Option<String> {
    let mut path = [0_u16; PATH_UNITS];
    let mut length = PATH_UNITS as u32;
    // SAFETY: the process handle is open, `path` holds `length` units and
    // both outlive the call.
    unsafe {
        QueryFullProcessImageNameW(
            HANDLE(process.as_raw_handle()),
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        )
    }
    .ok()?;
    let path = String::from_utf16_lossy(path.get(..length as usize)?);
    let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    Some(file.to_owned())
}

fn title(window: HWND) -> String {
    let mut text = [0_u16; limits::WINDOW_TITLE_MAX_UNITS];
    // SAFETY: the call accepts any window value and writes at most the
    // length of `text`. For another program's window it reads the title
    // Windows keeps, without calling into that program.
    let length = unsafe { GetWindowTextW(window, &mut text) };
    lossy(&text, length)
}

pub(super) fn class(window: HWND) -> String {
    let mut text = [0_u16; CLASS_UNITS];
    // SAFETY: the call accepts any window value and writes at most the
    // length of `text`.
    let length = unsafe { GetClassNameW(window, &mut text) };
    lossy(&text, length)
}

fn lossy(text: &[u16], length: i32) -> String {
    let length = usize::try_from(length).unwrap_or(0);
    String::from_utf16_lossy(text.get(..length).unwrap_or(text))
}

/// Brings a window in front, restoring it first when it is minimised.
/// Returns whether Windows did it.
///
/// Call this only in answer to a click by the user. Windows allows it
/// then, because the click made this app the one the user is working
/// with; at any other time it would be refused or would take the screen
/// away from the user.
pub fn bring_to_front(window: WindowId) -> bool {
    let handle = HWND(window.0 as *mut c_void);
    // SAFETY: all of these accept any value as a window and do nothing
    // for one that is no longer a window.
    unsafe {
        if !IsWindow(handle).as_bool() {
            return false;
        }
        if IsIconic(handle).as_bool() {
            let _ = ShowWindow(handle, SW_RESTORE);
        }
        SetForegroundWindow(handle).as_bool()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lists the real windows of this desktop. Tolerant: a session without
    /// a desktop has none. Prints a count only, never a title.
    #[test]
    fn the_open_windows_have_a_class_and_a_number() {
        let windows = visible();
        let named = windows.iter().filter(|window| !window.process.is_empty());
        println!(
            "windows: {} visible, {} with a known program",
            windows.len(),
            named.count()
        );
        assert!(windows.len() <= limits::WINDOWS_MAX);
        for window in &windows {
            assert!(!window.class.is_empty());
            assert_ne!(window.id.0, 0);
            assert!(!window.process.contains(['\\', '/']));
        }
    }
}
