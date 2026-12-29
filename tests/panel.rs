//! The panel window, on a desktop of its own that nobody sees. The desktop
//! around it and the clock are made up; the window, its messages and what
//! Windows makes of them are real.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;
use std::time::Duration;

use notch::dev::desktop::IsolatedDesktop;
use notch::panel::rig::Rig;
use notch::panel::{Intents, MediaIntent, PageIntent};
use notch::platform::display::Monitor;
use notch::platform::message::{Axis, Button, Message, PointerEvent};
use notch::platform::px::{PxPoint, PxRect};
use notch::platform::window::{self, WindowId, reply};
use notch::reveal::{Mode, State};
use notch::theme::reveal::{CLOSE_MS, DWELL_MS, HIDE_MS, PUSH_SETTLE_MS, REST_MS};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, SendMessageW,
    WM_DPICHANGED, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WindowFromPoint,
};

const FULL_HD: PxRect = PxRect::new(0, 0, 1920, 1080);
/// Places on a full HD monitor without scaling.
const ON_EDGE: PxPoint = PxPoint::new(960, 0);
const ON_NOTCH: PxPoint = PxPoint::new(960, 16);
const ON_PANEL: PxPoint = PxPoint::new(700, 150);
const FAR_AWAY: PxPoint = PxPoint::new(200, 800);
/// The middle of the small notch, counted from the corner of the window.
const NOTCH_IN_WINDOW: PxPoint = PxPoint::new(400, 16);
/// Long enough for any animation to come to rest.
const SETTLE_MS: u64 = 1500;

fn monitor(bounds: PxRect, dpi: u32) -> Monitor {
    Monitor {
        bounds,
        work: bounds,
        dpi,
    }
}

/// Runs a test on a desktop of its own.
fn on_a_hidden_desktop(test: impl FnOnce() + Send) {
    IsolatedDesktop::create().unwrap().run(test).unwrap();
}

fn rig_on(monitor: Monitor, mode: Mode, test: &str) -> Rig {
    let class = format!("Notch.Test.Panel.{}.{test}", std::process::id());
    Rig::new(&class, monitor, mode).unwrap()
}

fn rig(mode: Mode, test: &str) -> Rig {
    rig_on(monitor(FULL_HD, 96), mode, test)
}

/// A rig with the small notch out and at rest.
fn small(test: &str) -> Rig {
    let rig = rig(Mode::AlwaysVisible, test);
    rig.pass(SETTLE_MS);
    assert_eq!(rig.panel.state(), State::Small);
    rig
}

fn hwnd(window: WindowId) -> HWND {
    HWND(window.raw() as *mut c_void)
}

fn rect_of(window: WindowId) -> PxRect {
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for the write, and the call checks the window.
    unsafe { GetWindowRect(hwnd(window), &mut rect) }.unwrap();
    PxRect::new(rect.left, rect.top, rect.right, rect.bottom)
}

/// Whether Windows finds the panel at this pixel, as it does for a click.
fn windows_finds_it_at(window: WindowId, at: PxPoint) -> bool {
    // SAFETY: the call takes a plain point.
    unsafe { WindowFromPoint(POINT { x: at.x, y: at.y }) == hwnd(window) }
}

fn style_bits(window: WindowId) -> (u32, u32) {
    // SAFETY: both calls only read numbers of the window, which they check.
    unsafe {
        (
            GetWindowLongPtrW(hwnd(window), GWL_STYLE) as u32,
            GetWindowLongPtrW(hwnd(window), GWL_EXSTYLE) as u32,
        )
    }
}

#[derive(Default)]
struct Heard {
    pages: RefCell<Vec<PageIntent>>,
    media: RefCell<Vec<MediaIntent>>,
}

impl Intents for Heard {
    fn page(&self, intent: PageIntent) {
        self.pages.borrow_mut().push(intent);
    }

    fn media(&self, intent: MediaIntent) {
        self.media.borrow_mut().push(intent);
    }
}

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
fn clicks_pass_through_everywhere_but_on_the_shell() {
    on_a_hidden_desktop(|| {
        let rig = small("passthrough");
        let window = rig.panel.id();
        assert!(windows_finds_it_at(window, ON_NOTCH));
        // Inside the window, beside and below the notch.
        for beside in [ON_PANEL, PxPoint::new(960, 40), PxPoint::new(600, 5)] {
            assert!(!windows_finds_it_at(window, beside), "{beside:?}");
            assert_eq!(
                rig.send(Message::HitTest(beside)),
                Some(reply::NOTHING_HERE)
            );
        }
        assert_eq!(
            rig.send(Message::HitTest(ON_NOTCH)),
            Some(reply::ON_THE_WINDOW)
        );

        rig.point_at(Some(ON_NOTCH));
        rig.pass(u64::from(REST_MS) + SETTLE_MS);
        assert_eq!(rig.panel.state(), State::Open);
        assert!(windows_finds_it_at(window, ON_PANEL));
        assert!(!windows_finds_it_at(window, PxPoint::new(565, 100)));
        assert!(!windows_finds_it_at(window, PxPoint::new(960, 215)));
    });
}

#[test]
fn a_push_against_the_edge_reveals_and_a_touch_does_not() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "push");
        assert!(!window::is_visible(rig.panel.id()));
        rig.point_at(Some(ON_EDGE));
        // The mouse was still on its way up when the cursor got there.
        rig.push_up(900);
        rig.pass(u64::from(PUSH_SETTLE_MS) * 2);
        // A nudge is no push.
        rig.push_up(30);
        assert_eq!(rig.panel.state(), State::Hidden);
        assert!(!window::is_visible(rig.panel.id()));
        rig.push_up(60);
        rig.push_up(60);
        assert_eq!(rig.panel.state(), State::Small);
        assert!(window::is_visible(rig.panel.id()));
        assert!(rig.panel.is_animating());
    });
}

#[test]
fn resting_on_the_edge_reveals_after_the_dwell() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "dwell");
        rig.point_at(Some(ON_EDGE));
        rig.pass(u64::from(DWELL_MS) - 100);
        assert_eq!(rig.panel.state(), State::Hidden);
        rig.pass(200);
        assert_eq!(rig.panel.state(), State::Small);
        assert!(window::is_visible(rig.panel.id()));
    });
}

#[test]
fn it_opens_under_the_pointer_and_closes_and_hides_after_it_left() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "cycle");
        let window = rig.panel.id();
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        rig.point_at(Some(ON_NOTCH));
        rig.pass(u64::from(REST_MS) + 50);
        assert_eq!(rig.panel.state(), State::Open);
        rig.pass(SETTLE_MS);
        assert!(!rig.panel.is_animating());
        assert!(windows_finds_it_at(window, ON_PANEL));

        rig.point_at(Some(FAR_AWAY));
        rig.pass(u64::from(CLOSE_MS) - 100);
        assert_eq!(rig.panel.state(), State::Open);
        rig.pass(200);
        assert_eq!(rig.panel.state(), State::Small);
        rig.pass(u64::from(HIDE_MS) + 100);
        assert_eq!(rig.panel.state(), State::Hidden);
        rig.pass(SETTLE_MS);
        assert!(!window::is_visible(window));
        assert!(!rig.panel.is_animating());
    });
}

#[test]
fn nothing_is_drawn_once_it_is_hidden_or_at_rest() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "idle");
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        let at_rest = rig.panel.frame_stats().frames;
        assert!(at_rest > 5);
        // The real timers of the window get their chance too.
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(window::pump(), None);
        rig.pass(500);
        assert_eq!(rig.panel.frame_stats().frames, at_rest);

        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        assert!(!window::is_visible(rig.panel.id()));
        let hidden = rig.panel.frame_stats().frames;
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(window::pump(), None);
        rig.pass(5000);
        assert_eq!(rig.panel.frame_stats().frames, hidden);
    });
}

#[test]
fn dragging_the_notch_up_tucks_it_away_until_it_is_toggled_back() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "tuck");
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        let press = PointerEvent::Pressed(Button::Primary);
        rig.send(Message::Pointer(press, NOTCH_IN_WINDOW));
        rig.send(Message::Pointer(PointerEvent::Moved, PxPoint::new(400, 2)));
        assert_eq!(rig.panel.state(), State::Small);
        rig.send(Message::Pointer(
            PointerEvent::Moved,
            PxPoint::new(400, -20),
        ));
        assert_eq!(rig.panel.state(), State::Tucked);
        let release = PointerEvent::Released(Button::Primary);
        rig.send(Message::Pointer(release, PxPoint::new(400, -20)));
        rig.pass(SETTLE_MS);
        assert!(!window::is_visible(rig.panel.id()));

        rig.point_at(Some(ON_EDGE));
        rig.pass(u64::from(DWELL_MS) + 200);
        assert_eq!(rig.panel.state(), State::Tucked);
        rig.panel.toggle();
        assert_eq!(rig.panel.state(), State::Small);
    });
}

#[test]
fn a_click_on_the_notch_opens_it() {
    on_a_hidden_desktop(|| {
        let rig = small("click");
        let press = PointerEvent::Pressed(Button::Primary);
        let release = PointerEvent::Released(Button::Primary);
        rig.send(Message::Pointer(press, NOTCH_IN_WINDOW));
        rig.send(Message::Pointer(release, NOTCH_IN_WINDOW));
        assert_eq!(rig.panel.state(), State::Open);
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
fn the_wheel_and_the_middle_button_reach_the_music_and_the_pages() {
    on_a_hidden_desktop(|| {
        let rig = small("intents");
        let heard = Rc::new(Heard::default());
        rig.panel.connect(heard.clone());
        rig.send(Message::Wheel(Axis::Horizontal, 120));
        rig.send(Message::Wheel(Axis::Vertical, 120));
        rig.send(Message::Wheel(Axis::Vertical, -360));
        let press = PointerEvent::Pressed(Button::Middle);
        let release = PointerEvent::Released(Button::Middle);
        rig.send(Message::Pointer(press, NOTCH_IN_WINDOW));
        rig.send(Message::Pointer(release, NOTCH_IN_WINDOW));
        assert_eq!(
            *heard.media.borrow(),
            [
                MediaIntent::NextTrack,
                MediaIntent::VolumeStep(1),
                MediaIntent::VolumeStep(-3),
                MediaIntent::ToggleMute,
            ]
        );
        assert_eq!(rig.panel.state(), State::Small);

        rig.point_at(Some(ON_NOTCH));
        rig.pass(u64::from(REST_MS) + SETTLE_MS);
        assert_eq!(rig.panel.state(), State::Open);
        rig.send(Message::Wheel(Axis::Horizontal, -120));
        assert_eq!(*heard.pages.borrow(), [PageIntent::Previous]);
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
