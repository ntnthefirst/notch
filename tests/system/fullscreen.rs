//! The full-screen watch: a notice of Windows at the service window makes
//! it look at the screen and report what changed. The screen is the fake,
//! so no window of the user is looked at and nothing is asked of the
//! shell.

use std::cell::RefCell;
use std::rc::Rc;

use notch::fullscreen::fake::FakeScreen;
use notch::fullscreen::{
    Change, Owner, Reason, Rect, Screen, Sources, SystemScreen, UserState, Watcher, Window,
    WindowId,
};
use notch::platform::service_window::{ServiceWindow, message, taskbar_created};
use windows::Win32::UI::Shell::{ABN_FULLSCREENAPP, ABN_POSCHANGED};

use crate::support::{deliver, on_hidden_desktop, send, service_window};

/// The monitor of the panel, and a second one to its right.
const MAIN: Rect = Rect::new(0, 0, 1920, 1080);
const SIDE: Rect = Rect::new(1920, 0, 3840, 1080);

const VIDEO: WindowId = WindowId(1);
const EDITOR: WindowId = WindowId(2);

/// A borderless window that takes all of a monitor.
fn full(id: WindowId, monitor: Rect) -> Window {
    Window {
        id,
        root: id,
        client: monitor,
        monitor,
        visible: true,
        minimized: false,
        maximized: false,
        framed: false,
        cloaked: false,
        owner: Owner::Other,
    }
}

/// An ordinary window somewhere on a monitor.
fn normal(id: WindowId, monitor: Rect) -> Window {
    Window {
        client: Rect::new(
            monitor.left + 100,
            monitor.top + 131,
            monitor.left + 900,
            monitor.top + 700,
        ),
        framed: true,
        ..full(id, monitor)
    }
}

/// The watcher on a service window, with the fake screen behind it and a
/// list of the changes that were reported.
struct Fixture {
    window: ServiceWindow,
    screen: FakeScreen,
    watcher: Watcher,
    changes: Rc<RefCell<Vec<Change>>>,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        Self::with(tag, FakeScreen::new())
    }

    fn with(tag: &str, screen: FakeScreen) -> Self {
        let window = service_window(tag);
        let changes = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&changes);
        let watcher = Watcher::attach(&window, Box::new(screen.clone()), MAIN, move |change| {
            sink.borrow_mut().push(change);
        });
        Self {
            window,
            screen,
            watcher,
            changes,
        }
    }

    /// A window comes to the front, and Windows says so.
    fn bring_forward(&self, id: WindowId) {
        self.screen.bring_forward(Some(id));
        deliver(&self.window, message::FOREGROUND, 0, 0);
    }

    /// The shell says a full-screen app came or went.
    fn shell_notice(&self, opening: bool) {
        let notice = ABN_FULLSCREENAPP as usize;
        deliver(&self.window, message::APP_BAR, notice, isize::from(opening));
    }

    fn changes(&self) -> Vec<Change> {
        self.changes.borrow().clone()
    }
}

#[test]
fn the_watcher_asks_for_the_notices_and_starts_clear() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("start");
        assert!(fixture.screen.is_listening());
        assert_eq!(
            fixture.watcher.sources(),
            Sources {
                foreground: true,
                shell: true
            }
        );
        assert!(!fixture.watcher.is_full_screen());
        assert_eq!(fixture.watcher.reason(), None);
        assert!(fixture.changes().is_empty());
    });
}

#[test]
fn what_is_full_screen_at_the_start_is_known_without_a_report() {
    on_hidden_desktop(|| {
        let screen = FakeScreen::new();
        screen.put(full(VIDEO, MAIN));
        screen.bring_forward(Some(VIDEO));
        let fixture = Fixture::with("already", screen);

        assert_eq!(fixture.watcher.reason(), Some(Reason::App));
        assert!(fixture.changes().is_empty());

        fixture.screen.close(VIDEO);
        deliver(&fixture.window, message::FOREGROUND, 0, 0);
        assert_eq!(fixture.changes(), [Change::Ended]);
    });
}

#[test]
fn a_full_screen_window_coming_forward_starts_and_leaving_ends() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("forward");
        fixture.screen.put(normal(EDITOR, MAIN));
        fixture.screen.put(full(VIDEO, MAIN));

        fixture.bring_forward(EDITOR);
        assert!(fixture.changes().is_empty());

        fixture.bring_forward(VIDEO);
        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);
        assert!(fixture.watcher.is_full_screen());

        fixture.bring_forward(EDITOR);
        assert_eq!(
            fixture.changes(),
            [Change::Started(Reason::App), Change::Ended]
        );
        assert!(!fixture.watcher.is_full_screen());
    });
}

#[test]
fn a_window_that_turns_full_screen_in_place_is_seen_through_the_shell() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("in-place");
        fixture.screen.put(normal(VIDEO, MAIN));
        fixture.bring_forward(VIDEO);

        // The same window, still in front, now fills the monitor.
        fixture.screen.put(full(VIDEO, MAIN));
        assert!(!fixture.watcher.is_full_screen());
        fixture.shell_notice(true);
        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);

        fixture.screen.put(normal(VIDEO, MAIN));
        fixture.shell_notice(false);
        assert_eq!(
            fixture.changes(),
            [Change::Started(Reason::App), Change::Ended]
        );
    });
}

#[test]
fn the_shell_is_not_believed_about_another_monitor() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("other-monitor");
        fixture.screen.put(full(VIDEO, SIDE));
        fixture.bring_forward(VIDEO);
        fixture.shell_notice(true);
        assert!(fixture.changes().is_empty());
    });
}

#[test]
fn other_notices_to_an_app_bar_are_no_reason_to_look() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("other-notice");
        fixture.screen.put(full(VIDEO, MAIN));
        fixture.screen.bring_forward(Some(VIDEO));

        let notice = ABN_POSCHANGED as usize;
        deliver(&fixture.window, message::APP_BAR, notice, 0);
        assert!(fixture.changes().is_empty());
    });
}

#[test]
fn a_video_stays_full_screen_while_the_user_works_on_the_other_monitor() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("two-monitors");
        fixture.screen.put(full(VIDEO, MAIN));
        fixture.screen.put(normal(EDITOR, SIDE));

        fixture.bring_forward(VIDEO);
        fixture.bring_forward(EDITOR);
        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);

        // The video ends while the editor is still in front.
        fixture.screen.close(VIDEO);
        fixture.shell_notice(false);
        assert_eq!(
            fixture.changes(),
            [Change::Started(Reason::App), Change::Ended]
        );
    });
}

#[test]
fn looking_again_finds_what_no_notice_told() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("refresh");
        fixture.screen.put(full(VIDEO, MAIN));
        fixture.screen.bring_forward(Some(VIDEO));
        assert!(!fixture.watcher.is_full_screen());

        fixture.watcher.refresh();
        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);

        // Nothing changed, so nothing is reported twice.
        fixture.watcher.refresh();
        assert_eq!(fixture.changes().len(), 1);
    });
}

#[test]
fn the_panel_moving_to_another_monitor_is_judged_there() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("move");
        fixture.screen.put(full(VIDEO, SIDE));
        fixture.bring_forward(VIDEO);
        assert!(fixture.changes().is_empty());

        fixture.watcher.set_panel_monitor(SIDE);
        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);

        fixture.watcher.set_panel_monitor(MAIN);
        assert_eq!(
            fixture.changes(),
            [Change::Started(Reason::App), Change::Ended]
        );
    });
}

#[test]
fn a_change_of_the_monitors_is_a_reason_to_look() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("display");
        fixture.screen.put(full(VIDEO, MAIN));
        fixture.screen.bring_forward(Some(VIDEO));

        send(&fixture.window, message::DISPLAY_CHANGE, 0, 0);
        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);
    });
}

#[test]
fn presenting_starts_and_ends_like_a_full_screen_window() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("presenting");
        fixture.screen.set_user_state(UserState::Presentation);
        fixture.watcher.refresh();
        assert_eq!(fixture.watcher.reason(), Some(Reason::Presentation));

        fixture.screen.set_user_state(UserState::Ordinary);
        fixture.watcher.refresh();
        assert_eq!(
            fixture.changes(),
            [Change::Started(Reason::Presentation), Change::Ended]
        );
    });
}

#[test]
fn a_new_reason_while_full_screen_is_not_a_second_start() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("reason");
        fixture.screen.put(full(VIDEO, MAIN));
        fixture.bring_forward(VIDEO);
        fixture.screen.set_user_state(UserState::Presentation);
        fixture.watcher.refresh();

        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);
        assert_eq!(fixture.watcher.reason(), Some(Reason::Presentation));
    });
}

#[test]
fn the_shell_is_asked_again_when_explorer_made_a_new_taskbar() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("renew");
        assert_eq!(fixture.screen.renewals(), 0);
        fixture.screen.put(full(VIDEO, MAIN));
        fixture.screen.bring_forward(Some(VIDEO));

        deliver(&fixture.window, taskbar_created().unwrap(), 0, 0);

        assert_eq!(fixture.screen.renewals(), 1);
        // And it is a reason to look.
        assert_eq!(fixture.changes(), [Change::Started(Reason::App)]);
    });
}

#[test]
fn a_dropped_watcher_reports_nothing_more() {
    on_hidden_desktop(|| {
        let Fixture {
            window,
            screen,
            watcher,
            changes,
        } = Fixture::new("drop");
        drop(watcher);
        screen.put(full(VIDEO, MAIN));
        screen.bring_forward(Some(VIDEO));
        deliver(&window, message::FOREGROUND, 0, 0);
        assert!(changes.borrow().is_empty());
    });
}

#[test]
fn windows_describes_a_window_of_this_app_as_ours_and_not_as_an_app() {
    on_hidden_desktop(|| {
        let window = service_window("facts");
        // Only looked at: the real screen is not asked to listen.
        let screen = SystemScreen::new(window.handle());
        let id = WindowId(window.handle().raw().0 as isize);

        let described = screen.window(id).unwrap();

        assert_eq!(described.id, id);
        assert_eq!(described.root, id);
        assert_eq!(described.owner, Owner::Notch);
        assert!(!described.visible);
        assert!(!described.minimized);
        assert!(!described.framed);
        assert!(described.client.is_empty());
        assert!(!described.counts());

        drop(window);
        assert_eq!(screen.window(id), None);
    });
}
