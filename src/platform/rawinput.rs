//! Raw mouse input: what the mouse itself reports, before Windows turns it
//! into cursor movement. It keeps coming when the cursor is stopped by the
//! edge of the screen, which is the only way to tell a push against that
//! edge from a cursor that merely rests there.
//!
//! Windows delivers it as messages to one window, and only after that
//! window asked. Nothing is hooked and nothing runs inside other programs.

use std::ffi::c_void;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RID_INPUT, RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::RI_MOUSE_LEFT_BUTTON_DOWN;
use windows::core::Result;

use super::window::WindowId;

/// The mouse among the generic desktop controls, in the numbering that
/// input devices describe themselves with.
const GENERIC_DESKTOP: u16 = 0x01;
const MOUSE: u16 = 0x02;

/// One report of a mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RawMouse {
    /// How far the mouse moved, in its own units: right and down are
    /// positive. Zero for a device that reports positions instead of
    /// movement, such as a pen tablet or a remote session.
    pub dx: i32,
    pub dy: i32,
    /// The primary button went down in this report.
    pub primary_pressed: bool,
}

/// Starts delivering every mouse report to `window`, also while another
/// window has the keyboard.
pub fn listen_to_mouse(window: WindowId) -> Result<()> {
    register(RIDEV_INPUTSINK.0, window.hwnd())
}

/// Stops the delivery again. Until the next [`listen_to_mouse`] the mouse
/// costs this process nothing.
pub fn stop_listening_to_mouse() -> Result<()> {
    // Removing takes no window: it applies to the whole process.
    register(RIDEV_REMOVE.0, HWND::default())
}

fn register(flags: u32, target: HWND) -> Result<()> {
    let device = RAWINPUTDEVICE {
        usUsagePage: GENERIC_DESKTOP,
        usUsage: MOUSE,
        dwFlags: windows::Win32::UI::Input::RAWINPUTDEVICE_FLAGS(flags),
        hwndTarget: target,
    };
    // SAFETY: the slice holds one valid description and the size passed is
    // the size of one of them.
    unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) }
}

/// Reads the report behind a raw input message. Nothing when it is not
/// from a mouse or cannot be read.
pub fn read_mouse(handle: isize) -> Option<RawMouse> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: `input` is valid for a write of `size` bytes, which is its
    // own size, and a mouse report is never larger than the structure. A
    // handle that is not valid makes the call fail.
    let copied = unsafe {
        GetRawInputData(
            HRAWINPUT(handle as *mut c_void),
            RID_INPUT,
            Some((&raw mut input).cast::<c_void>()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if copied == u32::MAX || copied == 0 || input.header.dwType != RIM_TYPEMOUSE.0 {
        return None;
    }
    // SAFETY: the header says this is a mouse report, so that is the
    // member of the union Windows filled in. Reading the buttons through
    // either view of their union is reading plain numbers.
    let (mouse, buttons) = unsafe {
        let mouse = input.data.mouse;
        (mouse, mouse.Anonymous.Anonymous.usButtonFlags)
    };
    let relative = mouse.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 == 0;
    Some(RawMouse {
        dx: if relative { mouse.lLastX } else { 0 },
        dy: if relative { mouse.lLastY } else { 0 },
        primary_pressed: u32::from(buttons) & RI_MOUSE_LEFT_BUTTON_DOWN != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_that_is_not_one_reads_as_nothing() {
        assert_eq!(read_mouse(0), None);
        assert_eq!(read_mouse(0x1234_5678), None);
    }

    #[test]
    fn stopping_without_listening_does_no_harm() {
        // Windows reports that nothing was registered; either way nothing
        // is delivered afterwards.
        let _ = stop_listening_to_mouse();
    }
}
