//! The requests of the helper processes, answered on the thread of the
//! windows.
//!
//! The pipe is served on a thread of its own, which never touches the
//! state of the app. It puts each request in a queue, wakes the service
//! window with a message, and waits a bounded time for the answer. The
//! answering happens here, on the thread that owns the hub.
//!
//! Files that Explorer hands over come in the same way. They wait in an
//! inbox for the rest of their selection, and a timer of the service
//! window says when that selection is complete.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use crate::ai::hub::Hub;
use crate::ai::service::{self, WidgetHost};
use crate::handover::{Inbox, Incoming};
use crate::ipc::server::{self, Server};
use crate::ipc::{self, IpcError, Request, Response};
use crate::json::Value;
use crate::panel::Drops;
use crate::panel::clock::Clock;
use crate::platform::service_window::{Handle, ServiceWindow, Subscription, message, timer};
use crate::profile::Profile;

/// Said to a tool that makes a widget; tools read English.
pub const NO_WIDGETS: &str = "Notch cannot show widgets yet.";
/// Said to a helper that brings files while nothing takes them.
pub const NO_PLACE_FOR_FILES: &str = "Notch has no place for files yet.";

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

/// Where a complete selection goes.
type Deliver = Box<dyn FnMut(Incoming)>;

/// The files that helpers bring, and the timer that says when a selection
/// is complete.
struct Files {
    inbox: RefCell<Inbox<Deliver>>,
    taker: Rc<dyn Drops>,
    window: Handle,
    clock: Rc<dyn Clock>,
}

impl Files {
    fn new(window: Handle, clock: Rc<dyn Clock>, taker: Rc<dyn Drops>) -> Self {
        let to = Rc::clone(&taker);
        let deliver: Deliver = Box::new(move |incoming| to.handed(incoming.into_action()));
        Self {
            inbox: RefCell::new(Inbox::new(deliver)),
            taker,
            window,
            clock,
        }
    }

    /// Answers a request that brings files. Any other request comes back
    /// untouched.
    fn take(&self, request: Request) -> Result<Response, Request> {
        if !matches!(request, Request::Files { .. }) {
            return Err(request);
        }
        if !self.taker.takes_files() {
            // Taking them would say they were kept, converted or sent.
            return Ok(Response::Refused(NO_PLACE_FOR_FILES.to_owned()));
        }
        let Ok(mut inbox) = self.inbox.try_borrow_mut() else {
            // A selection is being handed out at this very moment.
            return Ok(Response::Refused(server::NO_TIME.to_owned()));
        };
        let now = self.clock.now().millis();
        let answer = inbox.take(request, now);
        let due = inbox.next_tick_ms();
        drop(inbox);
        self.wake_at(due, now);
        answer
    }

    /// Hands out every selection that is complete by now.
    fn tick(&self) {
        let Ok(mut inbox) = self.inbox.try_borrow_mut() else {
            return;
        };
        let now = self.clock.now().millis();
        let due = inbox.tick(now);
        drop(inbox);
        self.wake_at(due, now);
    }

    /// Sets the timer for the moment the next selection is complete, and
    /// stops it when no files wait.
    fn wake_at(&self, due: Option<u64>, now: u64) {
        let Some(due) = due else {
            self.window.stop_timer(timer::HANDOVER);
            return;
        };
        let wait = u32::try_from(due.saturating_sub(now)).unwrap_or(u32::MAX);
        // Windows only refuses a timer to a window that is going away, and
        // then the app is going with it.
        let _ = self.window.start_timer(timer::HANDOVER, wait.max(1));
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        self.window.stop_timer(timer::HANDOVER);
    }
}

/// The pipe, served for as long as this value lives.
pub struct Requests {
    // The ends on the window thread go first. A server that still waits
    // for an answer then hears at once that none will come, and stops
    // without sitting out its wait.
    _answering: Subscription,
    _ticking: Subscription,
    _server: Server,
}

impl Requests {
    /// Serves the pipe of `profile` on the thread of `window`. What a tool
    /// asks is answered out of `hub`, and files go to `taker`.
    pub fn serve(
        profile: &Profile,
        window: &ServiceWindow,
        hub: Rc<RefCell<Hub>>,
        clock: Rc<dyn Clock>,
        taker: Rc<dyn Drops>,
    ) -> Result<Self, IpcError> {
        let listener = server::listen(&ipc::endpoint(profile))?;
        let (calls, waiting) = mpsc::channel();
        // A window that is gone answers nothing: the server gives up on
        // the request by itself.
        let waker = window.handle().waker(message::REQUESTS);
        let server = Server::spawn(listener, server::forward(calls, move || waker.wake()))?;
        let files = Rc::new(Files::new(window.handle(), Rc::clone(&clock), taker));
        let incoming = Rc::clone(&files);
        let mut widgets = NoWidgets;
        let answering = window.subscribe(message::REQUESTS, move |_| {
            while let Ok(call) = waiting.try_recv() {
                let response = match incoming.take(call.request.clone()) {
                    Ok(response) => response,
                    Err(request) => match hub.try_borrow_mut() {
                        Ok(mut hub) => {
                            let now = clock.now().millis();
                            service::handle(&mut hub, &mut widgets, request, now)
                        }
                        Err(_) => Response::Refused(server::NO_TIME.to_owned()),
                    },
                };
                call.answer(response);
            }
        });
        let ticking = window.subscribe(message::TIMER, move |which| {
            if which.wparam == timer::HANDOVER {
                files.tick();
            }
        });
        Ok(Self {
            _answering: answering,
            _ticking: ticking,
            _server: server,
        })
    }
}
