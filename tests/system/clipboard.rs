//! The clipboard history on the service window, with the clipboard of a
//! test profile behind it: the one that exists inside the process, never
//! the one of Windows, which every desktop shares. Every test makes sure
//! of that before it asks anything of the port.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use notch::clipboard::history::Limits;
use notch::clipboard::listener::LiveHistory;
use notch::clipboard::paste::PasteMode;
use notch::clipboard::port::fake::{Clip, Event, FakePort};
use notch::clipboard::port::{Backing, PasteTarget, ReadError};
use notch::clipboard::watch::Outcome;
use notch::platform::service_window::{ServiceWindow, message, timer};
use notch::ports::Ports;
use notch::profile::Profile;
use notch::theme::clipboard::BUSY_RETRIES;

use crate::support::{deliver, on_hidden_desktop, service_window};

/// The ports of a test profile, after making sure that their clipboard is
/// the scripted one. The question reaches nothing outside the process,
/// whichever clipboard it is, and nothing is asked of the port before it.
fn test_ports(window: &ServiceWindow) -> Ports {
    let profile = Profile::test(Path::new("target/test-data/clipboard"));
    let ports = Ports::for_profile(&profile, window.handle());
    assert_eq!(ports.clipboard.backing(), Backing::Scripted);
    ports
}

/// The history on a service window, the scripted clipboard behind it, and
/// a list of what became of each change.
struct Fixture {
    window: ServiceWindow,
    scripted: FakePort,
    history: LiveHistory,
    outcomes: Rc<RefCell<Vec<Outcome>>>,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let window = service_window(tag);
        let ports = test_ports(&window);
        let scripted = ports.fakes.unwrap().clipboard;
        let outcomes = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&outcomes);
        let history = LiveHistory::attach(
            &window,
            ports.clipboard,
            Limits::default(),
            move |outcome| sink.borrow_mut().push(outcome),
        );
        Self {
            window,
            scripted,
            history,
            outcomes,
        }
    }

    /// What Windows does after a change of the clipboard: it posts a
    /// message to the window that listens.
    fn report_change(&self) {
        deliver(&self.window, message::CLIPBOARD_CHANGE, 0, 0);
    }

    /// A program copies something, and Windows reports it.
    fn copy(&self, clip: Clip) {
        self.scripted.copy(clip);
        self.report_change();
    }

    /// The timer for another look goes off.
    fn tick(&self) {
        deliver(&self.window, message::TIMER, timer::CLIPBOARD_RETRY, 0);
    }

    fn outcomes(&self) -> Vec<Outcome> {
        self.outcomes.borrow().clone()
    }

    fn kept(&self) -> usize {
        self.history.view(|watch| watch.history().len()).unwrap()
    }
}

#[test]
fn a_change_that_windows_reports_ends_up_in_the_history() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("clipboard-change");
        fixture.history.listen().unwrap();
        assert!(fixture.scripted.is_listening());

        fixture.copy(Clip::text("uit het script"));
        fixture.copy(Clip::files(&[r"C:\map\verslag.txt"]));

        let outcomes = fixture.outcomes();
        assert!(
            matches!(
                outcomes[..],
                [
                    Outcome::Recorded { known: false, .. },
                    Outcome::Recorded { known: false, .. }
                ]
            ),
            "{outcomes:?}"
        );
        assert_eq!(fixture.kept(), 2);
    });
}

#[test]
fn nothing_is_asked_of_the_clipboard_before_listening() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("clipboard-early");

        fixture.copy(Clip::text("te vroeg"));

        assert!(fixture.scripted.take_events().is_empty());
        assert!(fixture.outcomes().is_empty());
        assert_eq!(fixture.kept(), 0);
    });
}

#[test]
fn a_clipboard_that_another_program_holds_is_looked_at_again() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("clipboard-busy");
        fixture.history.listen().unwrap();
        fixture.scripted.hold_busy(2);

        fixture.copy(Clip::text("even geduld"));
        // Not reported while another look is still to come.
        assert!(fixture.outcomes().is_empty());
        fixture.tick();
        fixture.tick();

        let outcomes = fixture.outcomes();
        assert!(
            matches!(outcomes[..], [Outcome::Recorded { .. }]),
            "{outcomes:?}"
        );
        // No look is left to take: a late timer changes nothing.
        fixture.tick();
        assert_eq!(fixture.outcomes().len(), 1);
        assert_eq!(fixture.kept(), 1);
    });
}

#[test]
fn a_clipboard_that_stays_held_is_given_up_until_the_next_change() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("clipboard-held");
        fixture.history.listen().unwrap();
        fixture.scripted.hold_busy(BUSY_RETRIES + 1);

        fixture.copy(Clip::text("gemist"));
        for _ in 0..BUSY_RETRIES {
            fixture.tick();
        }
        assert_eq!(fixture.outcomes(), [Outcome::Failed(ReadError::Busy)]);
        assert_eq!(fixture.kept(), 0);

        fixture.copy(Clip::text("de volgende"));
        assert_eq!(fixture.kept(), 1);
    });
}

#[test]
fn an_item_is_pasted_into_the_window_that_had_the_keyboard() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("clipboard-paste");
        fixture.history.listen().unwrap();
        let target = PasteTarget(42);
        fixture.scripted.set_focused(Some(target));
        fixture.copy(Clip::text("plak mij"));
        let outcomes = fixture.outcomes();
        let [Outcome::Recorded { id, .. }] = outcomes[..] else {
            panic!("not recorded: {outcomes:?}");
        };

        fixture.scripted.take_events();
        let into = fixture.history.focused().unwrap();
        fixture.history.paste(id, PasteMode::Rich, into).unwrap();
        assert_eq!(
            fixture.scripted.take_events(),
            [Event::Wrote(1), Event::Pasted(target)]
        );

        // Windows reports the app's own write like any other change. It
        // is not recorded a second time.
        fixture.report_change();
        assert_eq!(fixture.outcomes().last(), Some(&Outcome::Own));
        assert_eq!(fixture.kept(), 1);
    });
}

#[test]
fn dropping_the_history_ends_the_listening() {
    on_hidden_desktop(|| {
        let fixture = Fixture::new("clipboard-drop");
        fixture.history.listen().unwrap();
        // Listening twice is listening once.
        fixture.history.listen().unwrap();
        let scripted = fixture.scripted.clone();
        assert_eq!(scripted.take_events(), [Event::Subscribed]);

        drop(fixture);

        assert!(!scripted.is_listening());
    });
}

#[test]
fn two_test_profiles_do_not_share_a_clipboard() {
    on_hidden_desktop(|| {
        let window = service_window("clipboard-apart");
        let first = test_ports(&window);
        let second = test_ports(&window);

        let before = second.clipboard.sequence();
        first
            .fakes
            .unwrap()
            .clipboard
            .copy(Clip::text("alleen hier"));

        assert_eq!(second.clipboard.sequence(), before);
    });
}
