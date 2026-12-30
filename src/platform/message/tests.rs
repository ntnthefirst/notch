//! Every message reads as what it means, and a made-up one reads back.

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
        decode(WM_MOUSEWHEEL, turned(120), packed(-7, 9)),
        Message::Wheel(Axis::Vertical, 120, PxPoint::new(-7, 9))
    );
    assert_eq!(
        decode(WM_MOUSEWHEEL, turned(-240) | 0x0008, 0),
        Message::Wheel(Axis::Vertical, -240, PxPoint::default())
    );
    assert_eq!(
        decode(WM_MOUSEHWHEEL, turned(-30), 0),
        Message::Wheel(Axis::Horizontal, -30, PxPoint::default())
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

#[cfg(feature = "dev")]
#[test]
fn a_message_that_is_made_up_reads_back_as_itself() {
    let at = PxPoint::new(-300, 17);
    for message in [
        Message::HitTest(at),
        Message::MouseActivate,
        Message::Pointer(PointerEvent::Moved, at),
        Message::Pointer(PointerEvent::Pressed(Button::Primary), at),
        Message::Pointer(PointerEvent::Released(Button::Primary), at),
        Message::Pointer(PointerEvent::Pressed(Button::Middle), at),
        Message::Pointer(PointerEvent::Released(Button::Middle), at),
        Message::PointerLeft,
        Message::Wheel(Axis::Vertical, -120, at),
        Message::Wheel(Axis::Horizontal, 40, at),
        Message::Touch(Touch::Down, at),
        Message::Touch(Touch::Moved, at),
        Message::Touch(Touch::Up, at),
        Message::OtherTouch,
        Message::TouchLeft,
        Message::KeyDown(0x27),
        Message::KeyUp(0x27),
        Message::Char(0xD83D),
        Message::Compose(Compose::Started),
        Message::Compose(Compose::Changed(0x0808)),
        Message::Compose(Compose::Ended),
        Message::Dismissed,
        Message::CaptureLost,
        Message::Timer(5),
        Message::SurroundingsChanged,
        Message::Activated(true),
        Message::Activated(false),
        Message::Close,
        Message::App(2, 9, -9),
    ] {
        let (number, wparam, lparam) = encode(message).unwrap();
        assert_eq!(decode(number, wparam, lparam), message);
    }
}

#[cfg(feature = "dev")]
#[test]
fn what_only_windows_can_send_is_not_made_up() {
    assert_eq!(encode(Message::RawInput(1)), None);
    assert_eq!(encode(Message::GetObject(0, 0)), None);
    assert_eq!(encode(Message::Destroyed), None);
    assert_eq!(encode(Message::Other), None);
    assert_eq!(encode(Message::App(u32::MAX, 0, 0)), None);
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

#[test]
fn only_the_first_finger_is_a_touch() {
    let first = FIRST_FINGER << 16;
    assert_eq!(
        decode(WM_POINTERDOWN, first | 5, packed(-3, 4)),
        Message::Touch(Touch::Down, PxPoint::new(-3, 4))
    );
    assert_eq!(
        decode(WM_POINTERUPDATE, 6, packed(1, 1)),
        Message::OtherTouch
    );
    assert_eq!(decode(WM_POINTERCAPTURECHANGED, 0, 0), Message::TouchLeft);
    assert_eq!(decode(WM_POINTERACTIVATE, 0, 0), Message::MouseActivate);
}

#[test]
fn closing_with_the_keyboard_is_not_closing_the_app() {
    // Windows keeps the lowest bits of a system command for itself.
    assert_eq!(
        decode(WM_SYSCOMMAND, SC_CLOSE as usize | 3, 0),
        Message::Dismissed
    );
    assert_eq!(decode(WM_SYSCOMMAND, 0xF020, 0), Message::Other);
}
