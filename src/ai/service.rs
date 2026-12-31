//! What the panel does with a request from a helper process.
//!
//! One function turns a request into changes to the hub and the widgets,
//! and into the answer to send back. Nothing here reaches anything else in
//! the panel: a request can only do what is spelled out below.

use super::hub::{AskError, Client, Hub};
use super::text;
use crate::ipc::{Request, Response};
use crate::json::{self, Value};
use crate::theme::ai as limits;

/// Said to a tool; tools read English.
pub const NO_TITLE: &str = "A notice needs a title.";
pub const BAD_WIDGET_ID: &str =
    "A widget id is 1 to 40 characters: lowercase letters, digits, - and _.";
pub const WIDGET_TOO_LARGE: &str = "The widget is too large.";
pub const NO_SUCH_WIDGET: &str = "There is no widget with that id.";
pub const NO_FILES_HERE: &str = "This part of Notch does not take files.";

/// Where widgets from tools are kept. A widget is data that the panel
/// draws with its own parts; the keeper decides whether the data is a
/// widget it knows.
pub trait WidgetHost {
    /// Keeps or replaces the widget `id`. A refusal is one sentence for
    /// the tool, in English.
    fn set(&mut self, id: &str, widget: &Value) -> Result<(), String>;
    /// Takes the widget away. False when there was none.
    fn remove(&mut self, id: &str) -> bool;
    /// The ids of the widgets that tools made.
    fn list(&self) -> Vec<String>;
}

/// Carries out one request.
pub fn handle(
    hub: &mut Hub,
    widgets: &mut dyn WidgetHost,
    request: Request,
    now_ms: u64,
) -> Response {
    match request {
        Request::Session(report) => {
            hub.report(&report, now_ms);
            Response::Done
        }
        Request::Notify {
            client,
            title,
            body,
        } => shown(hub.notify(&client, &title, &body, now_ms)),
        Request::Status {
            client,
            state,
            text,
        } => {
            hub.set_status(&client, state, &text, now_ms);
            Response::Done
        }
        Request::Ask {
            client,
            question,
            options,
            timeout_ms,
        } => asked(hub.ask(&client, &question, &options, timeout_ms, now_ms)),
        Request::Outcome { client, question } => outcome(hub, &client, question, now_ms),
        Request::Withdraw { client, question } => {
            hub.withdraw(&client.id, question, now_ms);
            Response::Done
        }
        Request::SetWidget { client, id, widget } => {
            hub.seen(&client, now_ms);
            set_widget(widgets, &id, &widget)
        }
        Request::RemoveWidget { client, id } => {
            hub.seen(&client, now_ms);
            remove_widget(widgets, &id)
        }
        Request::ListWidgets { client } => {
            hub.seen(&client, now_ms);
            list_widgets(widgets)
        }
        Request::ReadEvents { client, max } => read_events(hub, &client, max, now_ms),
        Request::Bye { client } => {
            hub.client_gone(&client.id, now_ms);
            Response::Done
        }
        // Files are not the AI side's to take, or to know of. The panel
        // gives them to `handover::Inbox` before a request gets here.
        Request::Files { .. } => refused(NO_FILES_HERE),
    }
}

fn shown(notice: Option<u64>) -> Response {
    match notice {
        Some(notice) => Response::Shown { notice },
        None => refused(NO_TITLE),
    }
}

fn asked(question: Result<u64, AskError>) -> Response {
    match question {
        Ok(question) => Response::Asked { question },
        Err(error) => refused(error.sentence()),
    }
}

fn outcome(hub: &mut Hub, client: &Client, question: u64, now_ms: u64) -> Response {
    hub.seen(client, now_ms);
    Response::Outcome(hub.outcome(&client.id, question, now_ms))
}

fn read_events(hub: &mut Hub, client: &Client, max: u32, now_ms: u64) -> Response {
    let max = max.min(limits::EVENTS_PER_READ_MAX);
    Response::Events(hub.read_events(client, max, now_ms))
}

fn set_widget(widgets: &mut dyn WidgetHost, id: &str, widget: &Value) -> Response {
    let Some(id) = text::name(id) else {
        return refused(BAD_WIDGET_ID);
    };
    if json::to_compact(widget).len() > limits::WIDGET_MAX_BYTES {
        return refused(WIDGET_TOO_LARGE);
    }
    match widgets.set(id, widget) {
        Ok(()) => Response::Done,
        Err(why) => Response::Refused(why),
    }
}

fn remove_widget(widgets: &mut dyn WidgetHost, id: &str) -> Response {
    match text::name(id) {
        Some(id) if widgets.remove(id) => Response::Done,
        Some(_) => refused(NO_SUCH_WIDGET),
        None => refused(BAD_WIDGET_ID),
    }
}

fn list_widgets(widgets: &dyn WidgetHost) -> Response {
    let mut ids = widgets.list();
    ids.truncate(limits::WIDGETS_LISTED_MAX);
    Response::Widgets(ids)
}

fn refused(why: &str) -> Response {
    Response::Refused(why.to_owned())
}

#[cfg(test)]
mod tests;
