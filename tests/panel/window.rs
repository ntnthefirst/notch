//! Styles, placement, activation and the keyboard.

use notch::platform::display::Monitor;
use notch::platform::message::Message;
use notch::platform::px::{PxPoint, PxRect};
use notch::platform::window::{self, WindowId, reply};
use notch::reveal::{Mode, State};
use notch::theme::reveal::REST_MS;
use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SendMessageW, WM_DPICHANGED, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::support::{
    FULL_HD, ON_NOTCH, SETTLE_MS, hwnd, monitor, on_a_hidden_desktop, rect_of, rig, rig_on, small,
    style_bits, windows_finds_it_at,
};

#[test]
fn the_window_floats_on_top_and_stays_out_of_the_taskbar_and_alt_tab() {
    on_a_hidden_desktop(|| {
        let rig = small("styles");
        let (style, extended) = style_bits(rig.panel.id());
        let wanted = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        assert_eq!(extended & wanted.0, wanted.0);
        assert_eq!(extended & WS_EX_APPWINDOW.0, 0);
        assert_eq!(style & WS_POPUP.0, WS_POPUP.0);
        assert_eq!(style & WS_CAPTION.0, 0);
        assert!(window::is_visible(rig.panel.id()));
    });
}

#[test]
fn it_hangs_in_the_top_middle_of_every_layout() {
    let taskbar_on_top = Monitor {
        bounds: FULL_HD,
        work: PxRect::new(0, 48, 1920, 1080),
        dpi: 96,
    };
    let layouts = [
        (monitor(FULL_HD, 96), PxRect::new(560, 0, 1360, 224)),
        (taskbar_on_top, PxRect::new(560, 48, 1360, 272)),
        (
            monitor(PxRect::new(-2560, -360, 0, 1080), 144),
            PxRect::new(-1880, -360, -680, -24),
        ),
        (
            monitor(PxRect::new(1920, 0, 5760, 2160), 192),
            PxRect::new(3040, 0, 4640, 448),
        ),
    ];
    on_a_hidden_desktop(|| {
        for (index, (screen, expected)) in layouts.into_iter().enumerate() {
            let rig = rig_on(screen, Mode::AlwaysVisible, &format!("layout{index}"));
            rig.pass(SETTLE_MS);
            assert_eq!(rect_of(rig.panel.id()), expected, "layout {index}");
            assert!(window::is_visible(rig.panel.id()));
        }
    });
}

#[test]
fn showing_it_and_clicking_it_leave_the_keyboard_where_it_was() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "noactivate");
        let own = hwnd(rig.panel.id());
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        assert!(window::is_visible(rig.panel.id()));
        // SAFETY: the three calls have no preconditions.
        let (active, focus, foreground) =
            unsafe { (GetActiveWindow(), GetFocus(), GetForegroundWindow()) };
        assert_ne!(active, own);
        assert_ne!(focus, own);
        assert_ne!(foreground, own);
        assert_eq!(
            rig.send(Message::MouseActivate),
            Some(reply::DO_NOT_ACTIVATE)
        );
    });
}

#[test]
fn another_scaling_or_another_screen_moves_and_resizes_it() {
    on_a_hidden_desktop(|| {
        let rig = small("dpi");
        let window = rig.panel.id();
        assert_eq!(rect_of(window), PxRect::new(560, 0, 1360, 224));

        rig.desk.monitor.set(Some(monitor(FULL_HD, 144)));
        let suggested = RECT::default();
        let dpi = 144usize | (144usize << 16);
        // SAFETY: this message carries a pointer to a rectangle, which
        // `suggested` is for as long as the call lasts.
        unsafe {
            SendMessageW(
                hwnd(window),
                WM_DPICHANGED,
                WPARAM(dpi),
                LPARAM(&raw const suggested as isize),
            )
        };
        assert_eq!(rect_of(window), PxRect::new(360, 0, 1560, 336));
        assert!(windows_finds_it_at(window, PxPoint::new(960, 24)));
        assert!(!windows_finds_it_at(window, PxPoint::new(960, 60)));

        let moved = Monitor {
            bounds: PxRect::new(0, 0, 2560, 1440),
            work: PxRect::new(0, 40, 2560, 1440),
            dpi: 96,
        };
        rig.desk.monitor.set(Some(moved));
        rig.send(Message::SurroundingsChanged);
        assert_eq!(rect_of(window), PxRect::new(880, 40, 1680, 264));

        rig.desk.monitor.set(None);
        rig.send(Message::SurroundingsChanged);
        assert!(!window::is_visible(window));
        rig.desk.monitor.set(Some(monitor(FULL_HD, 96)));
        rig.send(Message::SurroundingsChanged);
        assert!(window::is_visible(window));
        assert_eq!(rect_of(window), PxRect::new(560, 0, 1360, 224));
    });
}

#[test]
fn a_borrowed_keyboard_goes_back_when_asked_and_when_the_panel_hides() {
    const EDITOR: WindowId = WindowId::from_raw(0x00ED_1700);
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "keyboard");
        let own = rig.panel.id();
        rig.desk.foreground.set(Some(EDITOR));
        // Only an open panel has something to type in.
        assert!(!rig.panel.take_focus_for_typing());
        rig.panel.toggle();
        rig.point_at(Some(ON_NOTCH));
        rig.pass(u64::from(REST_MS) + SETTLE_MS);
        assert_eq!(rig.panel.state(), State::Open);

        assert!(rig.panel.take_focus_for_typing());
        assert_eq!(rig.desk.foreground.get(), Some(own));
        rig.panel.give_focus_back();
        assert_eq!(rig.desk.foreground.get(), Some(EDITOR));

        assert!(rig.panel.take_focus_for_typing());
        rig.panel.toggle();
        assert_eq!(rig.panel.state(), State::Tucked);
        assert_eq!(rig.desk.foreground.get(), Some(EDITOR));
    });
}
