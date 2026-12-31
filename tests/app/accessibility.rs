//! The panel of the running app and what a screen reader has to do with
//! it. What a reader finds on a panel is tested end to end in
//! `tests/accessibility`; here it is that the app answers and obeys.

use std::ffi::c_void;

use notch::accessibility::Request;
use notch::app::parts::Ask;
use notch::media::Command;
use notch::media::players::fake::Call;
use notch::settings::pages::Page;
use notch::ui::{Action, Id};
use windows::Win32::Foundation::{BOOL, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::UiaRootObjectId;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendMessageW, SystemParametersInfoW,
    WM_GETOBJECT,
};

use crate::pages::song;
use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const PLAY: Id = Id::new("media").child("play");

/// Whether the user has a screen reader on. It would hear of the panel of
/// a test as well, and start to speak.
pub fn a_screen_reader_runs() -> bool {
    let mut runs = BOOL(0);
    // SAFETY: this question writes one BOOL, to a place that is valid for
    // it, and changes nothing.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some((&raw mut runs).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    asked.is_err() || runs.as_bool()
}

/// Asks the panel what is on it, as UI Automation does.
fn ask_for_the_panel(app: &App) -> isize {
    let window = app.panel_window().hwnd();
    let root = LPARAM(UiaRootObjectId as isize);
    // SAFETY: the window is one of this thread, and the values are those
    // UI Automation sends.
    unsafe { SendMessageW(window, WM_GETOBJECT, WPARAM(0), root) }.0
}

#[test]
fn the_panel_answers_a_screen_reader_and_costs_nothing_after() {
    on_a_hidden_desktop(|| {
        if a_screen_reader_runs() {
            println!("skipped: a screen reader is on");
            return;
        }
        let app = App::with_pages("reader-answers");
        app.open(Page::Home);
        assert_ne!(ask_for_the_panel(&app), 0);
        app.stage().ask(Ask::Announce("Gekopieerd".to_owned()));
        app.pass(SETTLE_MS);
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn what_a_reader_presses_is_pressed() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("reader-presses");
        app.fakes().players.tell(song());
        app.open(Page::Media);
        app.until(|app| app.shows(PLAY));

        app.stage().ask(Ask::Reader(Request::Focus(PLAY)));
        let focused = app.look(|host, _| host.kit().interaction().focused());
        assert_eq!(focused, Some(PLAY));

        app.stage()
            .ask(Ask::Reader(Request::Act(Action::Activate(PLAY))));
        app.until(|app| {
            let calls = app.fakes().players.calls();
            calls
                .iter()
                .any(|call| matches!(call, Call::Send(_, Command::Pause)))
        });
    });
}
