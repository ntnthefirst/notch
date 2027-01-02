//! The tray icon: what the shell reports to the service window becomes a
//! command, and the icon comes back after Explorer made a new taskbar. The
//! notification area is the fake, so the real taskbar never gets an icon.

use std::cell::RefCell;
use std::rc::Rc;

use notch::platform::service_window::{ServiceWindow, message, taskbar_created, timer};
use notch::strings::Lang;
use notch::theme::tray::RETRIES;
use notch::tray::fake::{Call, FakeTray};
use notch::tray::{Anchor, Command, Look, Menu, Taskbar, TrayIcon};
use windows::Win32::UI::Shell::{NIN_SELECT, NINF_KEY};
use windows::Win32::UI::WindowsAndMessaging::{WM_CONTEXTMENU, WM_MOUSEMOVE};

use crate::support::{deliver, on_hidden_desktop, pump, send, service_window};

/// The tray icon on a service window, with the fake notification area
/// behind it and a list of the commands that were passed on.
struct Fixture {
    window: ServiceWindow,
    area: FakeTray,
    icon: TrayIcon,
    commands: Rc<RefCell<Vec<Command>>>,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        Self::with(tag, FakeTray::new())
    }

    fn with(tag: &str, area: FakeTray) -> Self {
        let window = service_window(tag);
        let commands = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&commands);
        let icon = TrayIcon::attach(&window, Box::new(area.clone()), Lang::Nl, move |command| {
            sink.borrow_mut().push(command);
        });
        Self {
            window,
            area,
            icon,
            commands,
        }
    }

    /// What the shell does when something happens to the icon: it posts
    /// the event to the window, with the place on screen.
    fn report(&self, event: u32, x: i16, y: i16) {
        let position = (x as u16 as usize) | ((y as u16 as usize) << 16);
        deliver(&self.window, message::TRAY, position, event as isize);
    }

    /// What Explorer does after a restart, sent to this window alone
    /// instead of to every window of the session.
    fn new_taskbar(&self) {
        deliver(&self.window, taskbar_created().unwrap(), 0, 0);
    }

    fn retry_timer(&self) {
        deliver(&self.window, message::TIMER, timer::TRAY_RETRY, 0);
    }

    fn commands(&self) -> Vec<Command> {
        self.commands.borrow().clone()
    }
}

fn look(taskbar: Taskbar, tooltip: &'static str) -> Look {
    Look { taskbar, tooltip }
}

#[test]
fn the_icon_is_added_with_its_tooltip_and_removed_on_exit() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("add");
        assert_eq!(fixture.area.icon(), Some(look(Taskbar::Dark, "Notch")));
        assert!(fixture.icon.is_present());

        let Fixture {
            area,
            icon,
            window: _window,
            ..
        } = fixture;
        drop(icon);

        assert_eq!(area.icon(), None);
        assert_eq!(area.calls().last(), Some(&Call::Remove));
    });
}

#[test]
fn a_click_and_the_keyboard_open_the_panel() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("click");
        fixture.report(NIN_SELECT, 10, 10);
        fixture.report(NIN_SELECT | NINF_KEY, 10, 10);
        assert_eq!(fixture.commands(), [Command::Open, Command::Open]);
    });
}

#[test]
fn a_right_click_opens_the_menu_there_and_passes_on_the_choice() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("menu");
        for command in Command::ALL {
            fixture.area.pick(Some(command));
            fixture.report(WM_CONTEXTMENU, 1890, -30);
        }
        assert_eq!(fixture.commands(), Command::ALL);

        let shown = Call::Choose(Menu::build(false, Lang::Nl), Anchor { x: 1890, y: -30 });
        let menus = fixture.area.calls();
        let times = menus.iter().filter(|call| **call == shown).count();
        assert_eq!(times, Command::ALL.len());
    });
}

#[test]
fn a_newer_version_is_only_told_in_the_menu() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("newer");
        fixture.area.pick(None);
        let before = fixture.area.icon();
        for newer in [true, false] {
            fixture.icon.set_newer(newer);
            assert_eq!(fixture.area.icon(), before);
            fixture.report(WM_CONTEXTMENU, 1, 2);
            let plain = Menu::build(false, Lang::Nl);
            let menu = if newer {
                plain.with_newer(Lang::Nl)
            } else {
                plain
            };
            let shown = Call::Choose(menu, Anchor { x: 1, y: 2 });
            assert_eq!(fixture.area.calls().last(), Some(&shown));
        }
    });
}

#[test]
fn a_dismissed_menu_and_other_reports_do_nothing() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("dismiss");
        fixture.area.pick(None);
        fixture.report(WM_CONTEXTMENU, 5, 5);
        fixture.report(WM_MOUSEMOVE, 5, 5);
        assert!(fixture.commands().is_empty());
    });
}

#[test]
fn a_hidden_panel_changes_the_tooltip_and_the_menu() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("hidden");
        fixture.icon.set_hidden(true);
        assert_eq!(
            fixture.area.icon(),
            Some(look(Taskbar::Dark, "Notch is verborgen"))
        );

        fixture.report(WM_CONTEXTMENU, 1, 2);
        let menu = Menu::build(true, Lang::Nl);
        assert_eq!(menu.label(Command::Toggle), Some("Weer tonen"));
        assert!(
            fixture
                .area
                .calls()
                .contains(&Call::Choose(menu, Anchor { x: 1, y: 2 }))
        );

        fixture.icon.set_hidden(false);
        assert_eq!(fixture.area.icon(), Some(look(Taskbar::Dark, "Notch")));
    });
}

#[test]
fn the_language_of_the_tooltip_and_the_menu_can_change() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("lang");
        fixture.icon.set_hidden(true);
        fixture.icon.set_language(Lang::En);
        assert_eq!(
            fixture.area.icon(),
            Some(look(Taskbar::Dark, "Notch is hidden"))
        );
        fixture.report(WM_CONTEXTMENU, 0, 0);
        let english = Call::Choose(Menu::build(true, Lang::En), Anchor { x: 0, y: 0 });
        assert!(fixture.area.calls().contains(&english));
    });
}

#[test]
fn the_icon_is_put_back_when_explorer_made_a_new_taskbar() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("restart");
        fixture.icon.set_hidden(true);
        fixture.area.forget();
        assert_eq!(fixture.area.icon(), None);

        fixture.new_taskbar();

        assert_eq!(
            fixture.area.icon(),
            Some(look(Taskbar::Dark, "Notch is verborgen"))
        );
        assert!(fixture.icon.is_present());
        // It still works afterwards.
        fixture.report(NIN_SELECT, 1, 1);
        assert_eq!(fixture.commands(), [Command::Open]);
    });
}

#[test]
fn the_icon_follows_the_theme_of_the_taskbar() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("theme");
        let before = fixture.area.calls().len();

        // A setting that has nothing to do with the taskbar.
        send(&fixture.window, message::SETTING_CHANGE, 0, 0);
        assert_eq!(fixture.area.calls().len(), before);

        fixture.area.set_taskbar(Taskbar::Light);
        send(&fixture.window, message::SETTING_CHANGE, 0, 0);
        assert_eq!(fixture.area.icon(), Some(look(Taskbar::Light, "Notch")));

        fixture.area.set_taskbar(Taskbar::Dark);
        send(&fixture.window, message::SETTING_CHANGE, 0, 0);
        assert_eq!(fixture.area.icon(), Some(look(Taskbar::Dark, "Notch")));
    });
}

#[test]
fn adding_is_tried_again_until_the_taskbar_is_there() {
    on_hidden_desktop(|| {
        let area = FakeTray::new();
        area.refuse_next(2);
        let fixture = Fixture::with("retry", area);
        assert!(!fixture.icon.is_present());

        // The real timer may add a tick of its own on a slow machine, so
        // the ticks are not counted, only what they lead to.
        for _ in 0..RETRIES {
            if fixture.icon.is_present() {
                break;
            }
            fixture.retry_timer();
        }
        assert!(fixture.icon.is_present());
        assert_eq!(fixture.area.icon(), Some(look(Taskbar::Dark, "Notch")));
        let attempts = fixture.area.calls();
        assert_eq!(attempts.len(), 3, "{attempts:?}");

        // The timer is no longer needed and a late one changes nothing.
        fixture.retry_timer();
        assert_eq!(fixture.area.calls().len(), 3);
    });
}

#[test]
fn trying_again_stops_after_a_while_and_starts_over_with_a_new_taskbar() {
    on_hidden_desktop(|| {
        let area = FakeTray::new();
        area.refuse_next(u32::MAX);
        let fixture = Fixture::with("give-up", area);

        for _ in 0..RETRIES + 5 {
            fixture.retry_timer();
        }
        let adds = |fixture: &Fixture| {
            let calls = fixture.area.calls();
            calls
                .iter()
                .filter(|call| matches!(call, Call::Add(_)))
                .count()
        };
        // The first attempt and every retry, and not one more.
        assert_eq!(adds(&fixture), 1 + RETRIES as usize);
        assert!(!fixture.icon.is_present());

        fixture.area.refuse_next(0);
        fixture.new_taskbar();
        assert!(fixture.icon.is_present());
    });
}

#[test]
fn a_timer_of_another_feature_is_not_taken_for_a_retry() {
    on_hidden_desktop(|| {
        let area = FakeTray::new();
        area.refuse_next(u32::MAX);
        let fixture = Fixture::with("other-timer", area);
        // Without the real timer, only the tick sent here arrives.
        fixture.window.handle().stop_timer(timer::TRAY_RETRY);
        let before = fixture.area.calls().len();
        deliver(&fixture.window, message::TIMER, timer::TRAY_RETRY + 1, 0);
        assert_eq!(fixture.area.calls().len(), before);
        // The tick that is meant for the icon does lead to an attempt.
        fixture.retry_timer();
        assert_eq!(fixture.area.calls().len(), before + 1);
    });
}

#[test]
fn a_new_taskbar_while_the_menu_is_open_is_handled_when_it_closes() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("busy");
        let window = fixture.window.handle();
        let area = fixture.area.clone();
        let new_taskbar = taskbar_created().unwrap();
        fixture.area.while_open(move || {
            area.forget();
            window.post(new_taskbar, Default::default()).unwrap();
            pump();
            // The notification area is busy with the menu.
            assert_eq!(area.icon(), None);
        });
        fixture.area.pick(Some(Command::Settings));

        fixture.report(WM_CONTEXTMENU, 3, 4);

        assert_eq!(fixture.area.icon(), Some(look(Taskbar::Dark, "Notch")));
        assert_eq!(fixture.commands(), [Command::Settings]);
    });
}

#[test]
fn an_icon_dropped_while_its_menu_is_open_goes_when_the_menu_closes() {
    on_hidden_desktop(|| {
        let Fixture {
            window,
            area,
            icon,
            commands,
        } = Fixture::new("drop-open");
        let held = Rc::new(RefCell::new(Some(icon)));
        let dropped = Rc::clone(&held);
        area.while_open(move || drop(dropped.borrow_mut().take()));
        area.pick(Some(Command::Quit));

        let position = 0;
        deliver(&window, message::TRAY, position, WM_CONTEXTMENU as isize);

        assert!(held.borrow().is_none());
        assert_eq!(area.icon(), None);
        // Nobody is left to take the command.
        assert!(commands.borrow().is_empty());
        // And the icon does not come back.
        deliver(&window, taskbar_created().unwrap(), 0, 0);
        assert_eq!(area.icon(), None);
    });
}
