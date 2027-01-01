//! Global shortcuts: a press that Windows reports to the service window
//! becomes the action it stands for. The shortcut table is the fake, so no
//! real key combination is claimed.

use std::cell::RefCell;
use std::rc::Rc;

use notch::hotkeys::fake::FakeHotkeys;
use notch::hotkeys::{Action, GlobalShortcuts, State};
use notch::platform::service_window::{ServiceWindow, message};
use notch::settings::shortcut::Shortcut;
use notch::settings::shortcuts::Shortcuts;

use crate::support::{deliver, on_hidden_desktop, service_window};

/// The shortcuts on a service window, with the fake table behind them and
/// a list of the actions that were passed on.
struct Fixture {
    window: ServiceWindow,
    table: FakeHotkeys,
    shortcuts: GlobalShortcuts,
    actions: Rc<RefCell<Vec<Action>>>,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let window = service_window(tag);
        let table = FakeHotkeys::new();
        let actions = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&actions);
        let shortcuts = GlobalShortcuts::attach(&window, Box::new(table.clone()), move |action| {
            sink.borrow_mut().push(action);
        });
        Self {
            window,
            table,
            shortcuts,
            actions,
        }
    }

    /// What Windows does when the shortcut registered under `id` is
    /// pressed: it posts `WM_HOTKEY` to the window.
    fn press(&self, id: i32) {
        deliver(&self.window, message::HOTKEY, id as usize, 0);
    }

    fn actions(&self) -> Vec<Action> {
        self.actions.borrow().clone()
    }
}

fn with_toggle(text: &str) -> Shortcuts {
    Shortcuts {
        toggle: Some(Shortcut::parse(text).unwrap()),
        ..Shortcuts::default()
    }
}

#[test]
fn a_pressed_shortcut_is_passed_on_as_its_action() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("press");
        fixture.shortcuts.apply(&Shortcuts::default());

        fixture.press(Action::Toggle.id());
        fixture.press(Action::OpenClipboard.id());
        fixture.press(Action::Toggle.id());

        assert_eq!(
            fixture.actions(),
            [Action::Toggle, Action::OpenClipboard, Action::Toggle]
        );
    });
}

#[test]
fn nothing_is_passed_on_before_the_settings_are_applied() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("early");
        fixture.press(Action::Toggle.id());
        assert!(fixture.actions().is_empty());
        assert!(fixture.table.calls().is_empty());
    });
}

#[test]
fn a_number_that_is_no_shortcut_of_ours_is_ignored() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("unknown");
        fixture.shortcuts.apply(&Shortcuts::default());

        fixture.press(0);
        fixture.press(99);
        fixture.press(-1);

        assert!(fixture.actions().is_empty());
    });
}

#[test]
fn a_shortcut_held_by_another_program_is_reported_and_never_fires() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("taken");
        fixture.table.take(Shortcut::TOGGLE);

        let report = fixture.shortcuts.apply(&Shortcuts::default());
        assert_eq!(report[0].state, State::Taken);
        assert_eq!(report[1].state, State::Active);

        fixture.press(Action::Toggle.id());
        fixture.press(Action::OpenClipboard.id());
        assert_eq!(fixture.actions(), [Action::OpenClipboard]);
    });
}

#[test]
fn changed_settings_are_registered_at_once_and_keep_working() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("change");
        fixture.shortcuts.apply(&Shortcuts::default());

        let changed = with_toggle("Ctrl+Alt+J");
        let report = fixture.shortcuts.apply(&changed);

        assert_eq!(report[0].state, State::Active);
        assert_eq!(
            fixture.table.registered(),
            [
                (Action::OpenClipboard, Shortcut::CLIPBOARD),
                (Action::Toggle, Shortcut::parse("Ctrl+Alt+J").unwrap())
            ]
        );
        fixture.press(Action::Toggle.id());
        assert_eq!(fixture.actions(), [Action::Toggle]);
    });
}

#[test]
fn the_shortcuts_are_given_back_when_the_listener_goes() {
    on_hidden_desktop(|| {
        let Fixture {
            window,
            table,
            shortcuts,
            actions,
        } = Fixture::new("drop");
        shortcuts.apply(&Shortcuts::default());
        assert_eq!(table.registered().len(), 2);

        drop(shortcuts);

        assert!(table.registered().is_empty());
        deliver(&window, message::HOTKEY, Action::Toggle.id() as usize, 0);
        assert!(actions.borrow().is_empty());
    });
}
