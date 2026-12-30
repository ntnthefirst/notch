//! Files that Explorer hands over arrive over the pipe, wait for the rest
//! of their selection, and go to whoever takes drops.

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use notch::app::requests::NO_PLACE_FOR_FILES;
use notch::ipc::{Request, Response};
use notch::platform::service_window::{message, timer};
use notch::platform::window;
use notch::shelf::targets::{Action, Target};
use notch::theme::handover::QUIET_MS;

use crate::requests::tool;
use crate::support::{App, on_a_hidden_desktop};

/// How long the timer of the app may take to go off.
const PATIENCE: Duration = Duration::from_secs(20);

const FIRST: &str = r"C:\made-up\one.png";
const SECOND: &str = r"C:\made-up\two.png";

fn files(action: Target, files: &[&str]) -> Request {
    Request::Files {
        action,
        files: files.iter().map(|&file| file.to_owned()).collect(),
    }
}

fn paths(files: &[&str]) -> Vec<PathBuf> {
    files.iter().map(PathBuf::from).collect()
}

impl App {
    /// The timer that says a selection is complete goes off.
    fn selection_timer(&self) {
        self.deliver(message::TIMER, timer::HANDOVER, 0);
    }
}

#[test]
fn files_of_one_selection_arrive_as_one_event_after_a_quiet_moment() {
    on_a_hidden_desktop(|| {
        let app = App::start("files-together");
        // Explorer starts a helper for every file of a selection.
        let first = app.call(files(Target::Convert, &[FIRST]));
        let second = app.call(files(Target::Convert, &[SECOND]));
        assert_eq!(first, Ok(Response::Taken { files: 1 }));
        assert_eq!(second, Ok(Response::Taken { files: 1 }));
        // More files of the selection may still come.
        app.clock.advance_ms(QUIET_MS - 1);
        app.selection_timer();
        assert!(app.taken.handed.borrow().is_empty());
        app.clock.advance_ms(1);
        app.selection_timer();
        let handed = app.taken.handed.borrow().clone();
        assert_eq!(handed, [Action::Convert(paths(&[FIRST, SECOND]))]);
        // Every selection arrives once.
        app.clock.advance_ms(10 * QUIET_MS);
        app.selection_timer();
        assert_eq!(app.taken.handed.borrow().len(), 1);
    });
}

#[test]
fn the_app_sets_the_timer_for_a_selection_by_itself() {
    on_a_hidden_desktop(|| {
        let app = App::start("files-timer");
        let answer = app.call(files(Target::Keep, &[FIRST]));
        assert_eq!(answer, Ok(Response::Taken { files: 1 }));
        // The clock of the test stands still, so only the timer of the
        // window can bring the files out, once the quiet moment is over.
        app.clock.advance_ms(QUIET_MS);
        let deadline = Instant::now() + PATIENCE;
        while app.taken.handed.borrow().is_empty() && Instant::now() < deadline {
            assert_eq!(window::pump(), None);
            thread::sleep(Duration::from_millis(2));
        }
        let handed = app.taken.handed.borrow().clone();
        assert_eq!(handed, [Action::Keep(paths(&[FIRST]))]);
    });
}

#[test]
fn files_are_turned_down_while_nothing_has_a_place_for_them() {
    on_a_hidden_desktop(|| {
        let app = App::start("files-no-place");
        app.taken.no_place.set(true);
        let answer = app.call(files(Target::Keep, &[FIRST]));
        assert_eq!(answer, Ok(Response::Refused(NO_PLACE_FOR_FILES.to_owned())));
        app.clock.advance_ms(10 * QUIET_MS);
        app.selection_timer();
        assert!(app.taken.handed.borrow().is_empty());
    });
}

#[test]
fn a_tool_is_still_answered_while_files_wait() {
    on_a_hidden_desktop(|| {
        let app = App::start("files-and-tools");
        let taken = app.call(files(Target::Phone, &[FIRST]));
        let listed = app.call(Request::ListWidgets { client: tool() });
        assert_eq!(taken, Ok(Response::Taken { files: 1 }));
        assert_eq!(listed, Ok(Response::Widgets(Vec::new())));
        app.clock.advance_ms(QUIET_MS);
        app.selection_timer();
        let handed = app.taken.handed.borrow().clone();
        assert_eq!(handed, [Action::SendToPhone(paths(&[FIRST]))]);
    });
}
