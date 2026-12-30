//! The requests of the helper processes, answered on the thread of the
//! windows.
//!
//! The pipe is served on a thread of its own, which never touches the
//! state of the app. It puts each request in a queue, wakes the service
//! window with a message, and waits a bounded time for the answer. The
//! answering happens here, on the thread that owns the hub.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use crate::ai::hub::Hub;
use crate::ai::service::{self, WidgetHost};
use crate::ipc::server::{self, Server};
use crate::ipc::{self, IpcError, Response};
use crate::json::Value;
use crate::panel::clock::Clock;
use crate::platform::service_window::{ServiceWindow, Subscription, message};
use crate::profile::Profile;

/// Said to a tool that makes a widget; tools read English.
pub const NO_WIDGETS: &str = "Notch cannot show widgets yet.";

/// Nothing keeps widgets yet, and a tool that brings one is told so.
struct NoWidgets;

impl WidgetHost for NoWidgets {
    fn set(&mut self, _: &str, _: &Value) -> Result<(), String> {
        Err(NO_WIDGETS.to_owned())
    }

    fn remove(&mut self, _: &str) -> bool {
        false
    }

    fn list(&self) -> Vec<String> {
        Vec::new()
    }
}

/// The pipe, served for as long as this value lives.
pub struct Requests {
    // The end on the window thread goes first. A server that still waits
    // for an answer then hears at once that none will come, and stops
    // without sitting out its wait.
    _answering: Subscription,
    _server: Server,
}

impl Requests {
    /// Serves the pipe of `profile` and answers every request out of
    /// `hub`, on the thread of `window`.
    pub fn serve(
        profile: &Profile,
        window: &ServiceWindow,
        hub: Rc<RefCell<Hub>>,
        clock: Rc<dyn Clock>,
    ) -> Result<Self, IpcError> {
        let listener = server::listen(&ipc::endpoint(profile))?;
        let (calls, waiting) = mpsc::channel();
        // A window that is gone answers nothing: the server gives up on
        // the request by itself.
        let waker = window.handle().waker(message::REQUESTS);
        let server = Server::spawn(listener, server::forward(calls, move || waker.wake()))?;
        let mut widgets = NoWidgets;
        let answering = window.subscribe(message::REQUESTS, move |_| {
            while let Ok(call) = waiting.try_recv() {
                let response = match hub.try_borrow_mut() {
                    Ok(mut hub) => {
                        let now = clock.now().millis();
                        service::handle(&mut hub, &mut widgets, call.request.clone(), now)
                    }
                    Err(_) => Response::Refused(server::NO_TIME.to_owned()),
                };
                call.answer(response);
            }
        });
        Ok(Self {
            _answering: answering,
            _server: server,
        })
    }
}
