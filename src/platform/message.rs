//! Window messages, read into values. Nothing here calls Windows: a message
//! and its two parameters go in, and what they mean comes out.

use windows::Win32::UI::WindowsAndMessaging::{
    PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, WA_INACTIVE, WM_ACTIVATE, WM_APP,
    WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_INPUT,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER,
};

use super::px::PxPoint;

/// The last message number an app may use for itself, counted from `WM_APP`.
const LAST_APP_MESSAGE: u32 = 0xBFFF;

/// A button of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Primary,
    Middle,
}

/// What the pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerEvent {
    Moved,
    Pressed(Button),
    Released(Button),
}

/// The direction a wheel or a touchpad scrolls in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Vertical,
    Horizontal,
}

/// A window message, as far as the app cares about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    /// Windows asks what is at this pixel of the desktop.
    HitTest(PxPoint),
    /// A click is about to make the window the active one.
    MouseActivate,
    /// The pointer moved or a button changed, at this pixel of the window.
    Pointer(PointerEvent, PxPoint),
    /// A wheel turned or two fingers slid over a touchpad. One notch of a
    /// wheel is 120; positive is away from the user, or to the right.
    Wheel(Axis, i32),
    /// Pointer messages no longer all come to this window.
    CaptureLost,
    /// Raw input is waiting under this handle.
    RawInput(isize),
    /// The timer with this number is due.
    Timer(usize),
    /// A monitor, the scaling, the work area or another setting of Windows
    /// changed, or the PC woke up.
    SurroundingsChanged,
    /// The window became the active one (`true`) or stopped being it.
    Activated(bool),
    /// Someone asks the window to close.
    Close,
    /// The window is being destroyed.
    Destroyed,
    /// A message of the app's own, numbered from zero, with its parameters.
    App(u32, usize, isize),
    /// Anything else.
    Other,
}

/// Reads a message and its parameters.
pub fn decode(message: u32, wparam: usize, lparam: isize) -> Message {
    match message {
        WM_NCHITTEST => Message::HitTest(point(lparam)),
        WM_MOUSEACTIVATE => Message::MouseActivate,
        WM_MOUSEMOVE => Message::Pointer(PointerEvent::Moved, point(lparam)),
        WM_LBUTTONDOWN => pressed(Button::Primary, lparam),
        WM_LBUTTONUP => released(Button::Primary, lparam),
        WM_MBUTTONDOWN => pressed(Button::Middle, lparam),
        WM_MBUTTONUP => released(Button::Middle, lparam),
        WM_MOUSEWHEEL => Message::Wheel(Axis::Vertical, wheel_delta(wparam)),
        WM_MOUSEHWHEEL => Message::Wheel(Axis::Horizontal, wheel_delta(wparam)),
        WM_CAPTURECHANGED => Message::CaptureLost,
        WM_INPUT => Message::RawInput(lparam),
        WM_TIMER => Message::Timer(wparam),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => Message::SurroundingsChanged,
        WM_POWERBROADCAST if is_resume(wparam) => Message::SurroundingsChanged,
        WM_ACTIVATE => Message::Activated(low_word(wparam as isize) != WA_INACTIVE as i32),
        WM_CLOSE => Message::Close,
        WM_DESTROY => Message::Destroyed,
        WM_APP..=LAST_APP_MESSAGE => Message::App(message - WM_APP, wparam, lparam),
        _ => Message::Other,
    }
}

fn pressed(button: Button, lparam: isize) -> Message {
    Message::Pointer(PointerEvent::Pressed(button), point(lparam))
}

fn released(button: Button, lparam: isize) -> Message {
    Message::Pointer(PointerEvent::Released(button), point(lparam))
}

/// The two coordinates packed into a message parameter. Each is a signed
/// 16-bit number, as a monitor left of or above the primary one has
/// negative coordinates.
fn point(lparam: isize) -> PxPoint {
    PxPoint::new(signed_word(lparam), signed_word(lparam >> 16))
}

fn signed_word(value: isize) -> i32 {
    i32::from(value as u16 as i16)
}

fn low_word(value: isize) -> i32 {
    i32::from(value as u16)
}

/// How far the wheel turned: the signed upper half of the lower 32 bits.
fn wheel_delta(wparam: usize) -> i32 {
    signed_word((wparam >> 16) as isize)
}

fn is_resume(wparam: usize) -> bool {
    wparam == PBT_APMRESUMEAUTOMATIC as usize || wparam == PBT_APMRESUMESUSPEND as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed(x: i16, y: i16) -> isize {
        ((y as u16 as isize) << 16) | (x as u16 as isize)
    }

    #[test]
    fn pointer_positions_keep_their_sign() {
        assert_eq!(
            decode(WM_MOUSEMOVE, 0, packed(12, 34)),
            Message::Pointer(PointerEvent::Moved, PxPoint::new(12, 34))
        );
        assert_eq!(
            decode(WM_NCHITTEST, 0, packed(-1920, -8)),
            Message::HitTest(PxPoint::new(-1920, -8))
        );
    }

    #[test]
    fn buttons_are_told_apart() {
        let at = PxPoint::new(5, 6);
        let lparam = packed(5, 6);
        assert_eq!(
            decode(WM_LBUTTONDOWN, 0, lparam),
            Message::Pointer(PointerEvent::Pressed(Button::Primary), at)
        );
        assert_eq!(
            decode(WM_LBUTTONUP, 0, lparam),
            Message::Pointer(PointerEvent::Released(Button::Primary), at)
        );
        assert_eq!(
            decode(WM_MBUTTONDOWN, 0, lparam),
            Message::Pointer(PointerEvent::Pressed(Button::Middle), at)
        );
        assert_eq!(
            decode(WM_MBUTTONUP, 0, lparam),
            Message::Pointer(PointerEvent::Released(Button::Middle), at)
        );
    }

    #[test]
    fn the_wheel_turns_both_ways_on_both_axes() {
        let turned = |delta: i16| (delta as u16 as usize) << 16;
        assert_eq!(
            decode(WM_MOUSEWHEEL, turned(120), 0),
            Message::Wheel(Axis::Vertical, 120)
        );
        assert_eq!(
            decode(WM_MOUSEWHEEL, turned(-240) | 0x0008, 0),
            Message::Wheel(Axis::Vertical, -240)
        );
        assert_eq!(
            decode(WM_MOUSEHWHEEL, turned(-30), 0),
            Message::Wheel(Axis::Horizontal, -30)
        );
    }

    #[test]
    fn changes_around_the_window_are_one_message() {
        for message in [WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE] {
            assert_eq!(decode(message, 0, 0), Message::SurroundingsChanged);
        }
        let resumed = PBT_APMRESUMEAUTOMATIC as usize;
        assert_eq!(
            decode(WM_POWERBROADCAST, resumed, 0),
            Message::SurroundingsChanged
        );
        // 4 is the PC going to sleep, which changes nothing yet.
        assert_eq!(decode(WM_POWERBROADCAST, 4, 0), Message::Other);
    }

    #[test]
    fn activation_reads_the_low_word_only() {
        assert_eq!(decode(WM_ACTIVATE, 1, 0), Message::Activated(true));
        assert_eq!(decode(WM_ACTIVATE, 2, 0), Message::Activated(true));
        // The high word says whether the window is minimised.
        assert_eq!(decode(WM_ACTIVATE, 1 << 16, 0), Message::Activated(false));
    }

    #[test]
    fn app_messages_are_numbered_from_zero() {
        assert_eq!(decode(WM_APP, 7, -3), Message::App(0, 7, -3));
        assert_eq!(decode(WM_APP + 5, 0, 0), Message::App(5, 0, 0));
        assert_eq!(decode(LAST_APP_MESSAGE + 1, 0, 0), Message::Other);
    }

    #[test]
    fn the_rest_is_named_or_left_alone() {
        assert_eq!(decode(WM_TIMER, 3, 0), Message::Timer(3));
        assert_eq!(decode(WM_INPUT, 0, 99), Message::RawInput(99));
        assert_eq!(decode(WM_CLOSE, 0, 0), Message::Close);
        assert_eq!(decode(WM_DESTROY, 0, 0), Message::Destroyed);
        assert_eq!(decode(WM_CAPTURECHANGED, 0, 0), Message::CaptureLost);
        assert_eq!(decode(WM_MOUSEACTIVATE, 0, 0), Message::MouseActivate);
        assert_eq!(decode(0, 0, 0), Message::Other);
    }
}
