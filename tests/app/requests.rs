//! A helper process reaches the app over the pipe, and the answer comes
//! out of the state of the app.

use std::thread;
use std::time::{Duration, Instant};

use notch::ai::hub::Client;
use notch::app::parts::widgets::NO_WIDGETS;
use notch::ipc::{self, IpcError, Request, Response, client};
use notch::json;
use notch::platform::window;

use crate::support::{App, on_a_hidden_desktop};

/// How long a call may take before the test gives up on it.
const PATIENCE: Duration = Duration::from_secs(20);

/// A helper process as the app knows it.
pub fn tool() -> Client {
    Client {
        id: "test-tool".to_owned(),
        tool: None,
        cwd: String::new(),
    }
}

impl App {
    /// Calls the app the way a helper process does, from another thread,
    /// while this one handles the messages of the app.
    pub fn call(&self, request: Request) -> Result<Response, IpcError> {
        let endpoint = ipc::endpoint(&self.profile);
        let caller = thread::spawn(move || client::call(&endpoint, &request));
        let deadline = Instant::now() + PATIENCE;
        while !caller.is_finished() && Instant::now() < deadline {
            assert_eq!(window::pump(), None);
            thread::sleep(Duration::from_millis(2));
        }
        assert!(caller.is_finished(), "the call did not come back");
        caller.join().unwrap()
    }
}

#[test]
fn a_notice_from_a_tool_reaches_the_hub() {
    on_a_hidden_desktop(|| {
        let app = App::start("notice");
        assert!(app.running.takes_requests());
        let answer = app.call(Request::Notify {
            client: tool(),
            title: "Build finished".to_owned(),
            body: String::new(),
        });
        let notices = app.running.hub().borrow().notices(0);
        let shown: Vec<_> = notices.iter().map(|notice| notice.id).collect();
        assert_eq!(answer, Ok(Response::Shown { notice: 1 }));
        assert_eq!(shown, [1]);
        assert_eq!(notices[0].title, "Build finished");
    });
}

#[test]
fn a_tool_that_brings_a_widget_hears_that_none_can_show_yet() {
    on_a_hidden_desktop(|| {
        let app = App::start("widget");
        let answer = app.call(Request::SetWidget {
            client: tool(),
            id: "build".to_owned(),
            widget: json::parse(r#"{"title":"Build"}"#).unwrap(),
        });
        assert_eq!(answer, Ok(Response::Refused(NO_WIDGETS.to_owned())));
        let listed = app.call(Request::ListWidgets { client: tool() });
        assert_eq!(listed, Ok(Response::Widgets(Vec::new())));
    });
}

#[test]
fn once_the_app_is_gone_a_tool_hears_that_notch_is_not_running() {
    on_a_hidden_desktop(|| {
        let app = App::start("gone");
        let endpoint = ipc::endpoint(&app.profile);
        drop(app);
        let request = Request::ListWidgets { client: tool() };
        assert_eq!(client::call(&endpoint, &request), Err(IpcError::NoPanel));
    });
}
