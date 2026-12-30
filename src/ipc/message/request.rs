//! Requests as JSON.

use super::Request;
use super::fields::{self, KIND, envelope};
use crate::ai::hub::{Change, Client, SessionReport, State};
use crate::json::{Object, Value};
use crate::shelf::targets::Target;

const CLIENT: &str = "client";
const QUESTION: &str = "question";
const ID: &str = "id";
const ACTION: &str = "action";
const FILES: &str = "files";

pub(super) fn encode(request: &Request) -> Object {
    match request {
        Request::Session(report) => session(report),
        Request::Notify {
            client,
            title,
            body,
        } => {
            let mut message = from(client, "notify");
            message.insert("title", title.as_str());
            message.insert("body", body.as_str());
            message
        }
        Request::Status {
            client,
            state,
            text,
        } => {
            let mut message = from(client, "status");
            message.insert("state", state.code());
            message.insert("text", text.as_str());
            message
        }
        Request::Ask {
            client,
            question,
            options,
            timeout_ms,
        } => {
            let mut message = from(client, "ask");
            message.insert(QUESTION, question.as_str());
            message.insert("options", fields::list(options));
            message.insert("timeout_ms", *timeout_ms);
            message
        }
        Request::Outcome { client, question } => about(client, "outcome", *question),
        Request::Withdraw { client, question } => about(client, "withdraw", *question),
        Request::SetWidget { client, id, widget } => {
            let mut message = from(client, "set_widget");
            message.insert(ID, id.as_str());
            message.insert("widget", widget.clone());
            message
        }
        Request::RemoveWidget { client, id } => {
            let mut message = from(client, "remove_widget");
            message.insert(ID, id.as_str());
            message
        }
        Request::ListWidgets { client } => from(client, "list_widgets"),
        Request::ReadEvents { client, max } => {
            let mut message = from(client, "read_events");
            message.insert("max", *max);
            message
        }
        Request::Bye { client } => from(client, "bye"),
        Request::Files { action, files } => files_for(*action, files),
    }
}

/// Files for the panel. There is no client in it: no AI tool sends this.
fn files_for(action: Target, files: &[String]) -> Object {
    let mut message = envelope(FILES);
    message.insert(ACTION, action_code(action));
    message.insert(FILES, fields::list(files));
    message
}

/// A message of this kind from this client.
fn from(client: &Client, kind: &str) -> Object {
    let mut message = envelope(kind);
    message.insert(CLIENT, fields::client_to_json(client));
    message
}

/// A message from this client about one of its questions.
fn about(client: &Client, kind: &str, question: u64) -> Object {
    let mut message = from(client, kind);
    message.insert(QUESTION, question);
    message
}

fn session(report: &SessionReport) -> Object {
    let mut message = envelope("session");
    fields::put_tool(&mut message, report.tool);
    message.insert("session", report.session.as_str());
    message.insert("cwd", report.cwd.as_str());
    message.insert("change", change_code(report.change));
    if let Some(said) = &report.message {
        message.insert("message", said.as_str());
    }
    message
}

const fn change_code(change: Change) -> &'static str {
    match change {
        Change::Opened => "opened",
        Change::Prompt => "prompt",
        Change::State(state) => state.code(),
        Change::Idle => "idle",
        Change::Ended => "ended",
    }
}

fn change(code: &str) -> Option<Change> {
    Some(match code {
        "opened" => Change::Opened,
        "prompt" => Change::Prompt,
        "idle" => Change::Idle,
        "ended" => Change::Ended,
        state => Change::State(State::from_code(state)?),
    })
}

/// The word in a message for what to do with files. Never change one: a
/// helper and a panel of different builds may meet.
const fn action_code(action: Target) -> &'static str {
    match action {
        Target::Keep => "keep",
        Target::Convert => "convert",
        Target::Phone => "phone",
    }
}

fn action(code: &str) -> Option<Target> {
    Target::ALL
        .into_iter()
        .find(|action| action_code(*action) == code)
}

fn session_report(message: &Object) -> Option<SessionReport> {
    Some(SessionReport {
        tool: fields::tool(message)?,
        session: fields::text(message, "session")?,
        cwd: fields::text(message, "cwd")?,
        change: change(&fields::text(message, "change")?)?,
        message: match message.get("message") {
            None => None,
            Some(said) => Some(said.as_str()?.to_owned()),
        },
    })
}

pub(super) fn decode(message: &Object) -> Option<Request> {
    let kind = message.get(KIND)?.as_str()?;
    // These two come from helpers that are no client of the AI side.
    match kind {
        "session" => return session_report(message).map(Request::Session),
        FILES => {
            return Some(Request::Files {
                action: action(&fields::text(message, ACTION)?)?,
                files: fields::texts(message, FILES)?,
            });
        }
        _ => {}
    }
    let client = fields::client(message)?;
    let question = || fields::whole(message, QUESTION);
    Some(match kind {
        "notify" => Request::Notify {
            client,
            title: fields::text(message, "title")?,
            body: fields::text(message, "body")?,
        },
        "status" => Request::Status {
            client,
            state: State::from_code(&fields::text(message, "state")?)?,
            text: fields::text(message, "text")?,
        },
        "ask" => Request::Ask {
            client,
            question: fields::text(message, QUESTION)?,
            options: fields::texts(message, "options")?,
            timeout_ms: fields::whole(message, "timeout_ms")?,
        },
        "outcome" => Request::Outcome {
            client,
            question: question()?,
        },
        "withdraw" => Request::Withdraw {
            client,
            question: question()?,
        },
        "set_widget" => Request::SetWidget {
            client,
            id: fields::text(message, ID)?,
            widget: widget(message)?,
        },
        "remove_widget" => Request::RemoveWidget {
            client,
            id: fields::text(message, ID)?,
        },
        "list_widgets" => Request::ListWidgets { client },
        "read_events" => Request::ReadEvents {
            client,
            max: u32::try_from(fields::whole(message, "max")?).ok()?,
        },
        "bye" => Request::Bye { client },
        _ => return None,
    })
}

/// A widget is a JSON object; what is in it is for the widgets to judge.
fn widget(message: &Object) -> Option<Value> {
    let widget = message.get("widget")?;
    widget.as_object().map(|_| widget.clone())
}
