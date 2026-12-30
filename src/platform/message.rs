//! Window messages, read into values. Nothing here calls Windows: a message
//! and its two parameters go in, and what they mean comes out.

use windows::Win32::UI::WindowsAndMessaging::{
    PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, SC_CLOSE, WA_INACTIVE, WM_ACTIVATE, WM_APP,
    WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_GETOBJECT, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION, WM_INPUT,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_POINTERACTIVATE, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERLEAVE, WM_POINTERUP,
    WM_POINTERUPDATE, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_SYSCOMMAND, WM_TIMER,
};

use super::px::PxPoint;

/// The last message number an app may use for itself, counted from `WM_APP`.
const LAST_APP_MESSAGE: u32 = 0xBFFF;
/// The pointer left the window, as asked for with `TrackMouseEvent`. The
/// `windows` crate files this number under the common controls, of which
/// nothing else is needed here.
const WM_MOUSELEAVE: u32 = 0x02A3;
/// In the upper half of the first value of a touch: this is the first
/// finger on the screen, not another one beside it.
const FIRST_FINGER: usize = 0x2000;
/// The bits of a system command that say which one it is. Windows uses the
/// others itself.
const COMMAND_BITS: usize = 0xFFF0;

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

/// What a finger or a pen did on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Down,
    Moved,
    Up,
}

/// What an input method is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compose {
    Started,
    /// Its text changed. The number says what of it can be read.
    Changed(u32),
    Ended,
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
    /// The pointer went off the window, after the window asked to be told.
    PointerLeft,
    /// A wheel turned or two fingers slid over a touchpad, with the pointer
    /// at this pixel of the desktop. One notch of a wheel is 120; positive
    /// is away from the user, or to the right.
    Wheel(Axis, i32, PxPoint),
    /// The first finger on the screen, or a pen, at this pixel of the
    /// desktop.
    Touch(Touch, PxPoint),
    /// A finger beside the first one. It means nothing here, and Windows
    /// must not make a mouse of it.
    OtherTouch,
    /// Whatever touched the window is gone, or belongs to another window.
    TouchLeft,
    /// The key with this virtual-key code went down, or repeats.
    KeyDown(u16),
    KeyUp(u16),
    /// One UTF-16 unit of typed text.
    Char(u16),
    /// An input method is at work.
    Compose(Compose),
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
    /// The user closes the window with the keyboard, as with Alt+F4.
    Dismissed,
    /// A screen reader or another tool asks what is in the window.
    GetObject(usize, isize),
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
        WM_MOUSEACTIVATE | WM_POINTERACTIVATE => Message::MouseActivate,
        WM_MOUSEMOVE => Message::Pointer(PointerEvent::Moved, point(lparam)),
        WM_LBUTTONDOWN => pressed(Button::Primary, lparam),
        WM_LBUTTONUP => released(Button::Primary, lparam),
        WM_MBUTTONDOWN => pressed(Button::Middle, lparam),
        WM_MBUTTONUP => released(Button::Middle, lparam),
        WM_MOUSELEAVE => Message::PointerLeft,
        WM_MOUSEWHEEL => Message::Wheel(Axis::Vertical, wheel_delta(wparam), point(lparam)),
        WM_MOUSEHWHEEL => Message::Wheel(Axis::Horizontal, wheel_delta(wparam), point(lparam)),
        WM_POINTERDOWN => touched(Touch::Down, wparam, lparam),
        WM_POINTERUPDATE => touched(Touch::Moved, wparam, lparam),
        WM_POINTERUP => touched(Touch::Up, wparam, lparam),
        WM_POINTERLEAVE | WM_POINTERCAPTURECHANGED => Message::TouchLeft,
        // The code of a key, and a UTF-16 unit, fill the lower half.
        WM_KEYDOWN => Message::KeyDown(wparam as u16),
        WM_KEYUP => Message::KeyUp(wparam as u16),
        WM_CHAR => Message::Char(wparam as u16),
        WM_IME_STARTCOMPOSITION => Message::Compose(Compose::Started),
        WM_IME_COMPOSITION => Message::Compose(Compose::Changed(lparam as u32)),
        WM_IME_ENDCOMPOSITION => Message::Compose(Compose::Ended),
        WM_CAPTURECHANGED => Message::CaptureLost,
        WM_INPUT => Message::RawInput(lparam),
        WM_TIMER => Message::Timer(wparam),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => Message::SurroundingsChanged,
        WM_POWERBROADCAST if is_resume(wparam) => Message::SurroundingsChanged,
        WM_ACTIVATE => Message::Activated(low_word(wparam as isize) != WA_INACTIVE as i32),
        WM_SYSCOMMAND if wparam & COMMAND_BITS == SC_CLOSE as usize => Message::Dismissed,
        WM_GETOBJECT => Message::GetObject(wparam, lparam),
        WM_CLOSE => Message::Close,
        WM_DESTROY => Message::Destroyed,
        WM_APP..=LAST_APP_MESSAGE => Message::App(message - WM_APP, wparam, lparam),
        _ => Message::Other,
    }
}

/// A message and its parameters, as Windows would send it. Nothing for a
/// message that carries a handle or a pointer, or that only Windows can
/// send: those cannot be made up.
#[cfg(feature = "dev")]
pub fn encode(message: Message) -> Option<(u32, usize, isize)> {
    let turned = |delta: i32| (delta as i16 as u16 as usize) << 16;
    Some(match message {
        Message::HitTest(at) => (WM_NCHITTEST, 0, pack(at)),
        Message::MouseActivate => (WM_MOUSEACTIVATE, 0, 0),
        Message::Pointer(PointerEvent::Moved, at) => (WM_MOUSEMOVE, 0, pack(at)),
        Message::Pointer(PointerEvent::Pressed(Button::Primary), at) => {
            (WM_LBUTTONDOWN, 0, pack(at))
        }
        Message::Pointer(PointerEvent::Released(Button::Primary), at) => {
            (WM_LBUTTONUP, 0, pack(at))
        }
        Message::Pointer(PointerEvent::Pressed(Button::Middle), at) => {
            (WM_MBUTTONDOWN, 0, pack(at))
        }
        Message::Pointer(PointerEvent::Released(Button::Middle), at) => (WM_MBUTTONUP, 0, pack(at)),
        Message::PointerLeft => (WM_MOUSELEAVE, 0, 0),
        Message::Wheel(Axis::Vertical, delta, at) => (WM_MOUSEWHEEL, turned(delta), pack(at)),
        Message::Wheel(Axis::Horizontal, delta, at) => (WM_MOUSEHWHEEL, turned(delta), pack(at)),
        Message::Touch(touch, at) => {
            let number = match touch {
                Touch::Down => WM_POINTERDOWN,
                Touch::Moved => WM_POINTERUPDATE,
                Touch::Up => WM_POINTERUP,
            };
            (number, FIRST_FINGER << 16, pack(at))
        }
        Message::OtherTouch => (WM_POINTERDOWN, 0, 0),
        Message::TouchLeft => (WM_POINTERLEAVE, 0, 0),
        Message::KeyDown(key) => (WM_KEYDOWN, usize::from(key), 0),
        Message::KeyUp(key) => (WM_KEYUP, usize::from(key), 0),
        Message::Char(unit) => (WM_CHAR, usize::from(unit), 0),
        Message::Compose(Compose::Started) => (WM_IME_STARTCOMPOSITION, 0, 0),
        Message::Compose(Compose::Changed(what)) => (WM_IME_COMPOSITION, 0, what as isize),
        Message::Compose(Compose::Ended) => (WM_IME_ENDCOMPOSITION, 0, 0),
        Message::Dismissed => (WM_SYSCOMMAND, SC_CLOSE as usize, 0),
        Message::CaptureLost => (WM_CAPTURECHANGED, 0, 0),
        Message::Timer(number) => (WM_TIMER, number, 0),
        Message::SurroundingsChanged => (WM_DISPLAYCHANGE, 0, 0),
        Message::Activated(active) => (WM_ACTIVATE, usize::from(active), 0),
        Message::Close => (WM_CLOSE, 0, 0),
        Message::App(number, wparam, lparam) if number <= LAST_APP_MESSAGE - WM_APP => {
            (WM_APP + number, wparam, lparam)
        }
        Message::RawInput(_)
        | Message::GetObject(..)
        | Message::Destroyed
        | Message::App(..)
        | Message::Other => return None,
    })
}

/// Two coordinates in one message parameter.
#[cfg(feature = "dev")]
fn pack(at: PxPoint) -> isize {
    ((at.y as i16 as u16 as isize) << 16) | (at.x as i16 as u16 as isize)
}

fn pressed(button: Button, lparam: isize) -> Message {
    Message::Pointer(PointerEvent::Pressed(button), point(lparam))
}

fn released(button: Button, lparam: isize) -> Message {
    Message::Pointer(PointerEvent::Released(button), point(lparam))
}

/// A touch of the first finger or a pen. Its place is one of the desktop.
fn touched(touch: Touch, wparam: usize, lparam: isize) -> Message {
    if (wparam >> 16) & FIRST_FINGER == 0 {
        return Message::OtherTouch;
    }
    Message::Touch(touch, point(lparam))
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
mod tests;
