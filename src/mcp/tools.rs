//! The tools an AI tool gets from Notch, and nothing besides them.
//!
//! This list is the whole surface. There is no tool for the clipboard,
//! notes, the calendar, Windows notifications, files or keystrokes, and no
//! argument that leads to them: every argument ends up as text or data on
//! the AI page. A test pins the list so that it cannot grow unnoticed.

use super::schema::{self, Field, Kind};
use crate::ai::hub::{Client, State};
use crate::ipc::Request;
use crate::json::{Object, Value};
use crate::theme::ai as limits;
use crate::theme::clock::SECOND_MS;

pub struct Tool {
    pub name: &'static str,
    /// For the AI tool that reads the list. AI tools read English.
    pub about: &'static str,
    pub fields: &'static [Field],
}

const TIMEOUT_MIN_S: u64 = limits::QUESTION_TIMEOUT_MIN_MS / SECOND_MS;
const TIMEOUT_MAX_S: u64 = limits::QUESTION_TIMEOUT_MAX_MS / SECOND_MS;

const STATES: &[&str] = &[
    State::Working.code(),
    State::Waiting.code(),
    State::Done.code(),
];

const WIDGET_ID: Field = Field {
    name: "id",
    kind: Kind::Name,
    required: true,
    about: "The name of the widget: lowercase letters, digits, - and _.",
};

pub const TOOLS: [Tool; 7] = [
    Tool {
        name: "notify",
        about: "Show a short notice from you in the user's Notch panel.",
        fields: &[
            Field {
                name: "title",
                kind: Kind::Text {
                    max_chars: limits::NOTICE_TITLE_MAX_CHARS,
                },
                required: true,
                about: "One short line.",
            },
            Field {
                name: "body",
                kind: Kind::Text {
                    max_chars: limits::NOTICE_BODY_MAX_CHARS,
                },
                required: false,
                about: "A sentence or two of detail.",
            },
        ],
    },
    Tool {
        name: "set_status",
        about: "Set what your session shows in Notch: working, waiting (for the user) or done.",
        fields: &[
            Field {
                name: "state",
                kind: Kind::Choice(STATES),
                required: true,
                about: "Where your work stands.",
            },
            Field {
                name: "text",
                kind: Kind::Text {
                    max_chars: limits::MESSAGE_MAX_CHARS,
                },
                required: false,
                about: "One line about what you are doing or what you need.",
            },
        ],
    },
    Tool {
        name: "ask_user",
        about: "Ask the user a multiple-choice question in Notch and wait for the answer. \
                The result is the option the user chose, or it says that there was no \
                answer. No answer is never consent. Notch shows all options the same way: \
                there is no default and no recommended option.",
        fields: &[
            Field {
                name: "question",
                kind: Kind::Text {
                    max_chars: limits::QUESTION_MAX_CHARS,
                },
                required: true,
                about: "The question, complete enough to answer without other context.",
            },
            Field {
                name: "options",
                kind: Kind::Texts {
                    min: limits::OPTIONS_MIN,
                    max: limits::OPTIONS_MAX,
                    max_chars: limits::OPTION_MAX_CHARS,
                },
                required: true,
                about: "The answers to choose from, each different.",
            },
            Field {
                name: "timeout_seconds",
                kind: Kind::Whole {
                    min: TIMEOUT_MIN_S,
                    max: TIMEOUT_MAX_S,
                },
                required: false,
                about: "How long to wait for the user. Without it: 120 seconds.",
            },
        ],
    },
    Tool {
        name: "set_widget",
        about: "Put a small widget in the Notch panel, or replace the one with the same id. \
                A widget is data that Notch draws itself; it cannot hold code.",
        fields: &[
            WIDGET_ID,
            Field {
                name: "widget",
                kind: Kind::Data {
                    max_bytes: limits::WIDGET_MAX_BYTES,
                },
                required: true,
                about: "The widget as a JSON object. Notch refuses what it does not know.",
            },
        ],
    },
    Tool {
        name: "remove_widget",
        about: "Take a widget that a tool made out of the Notch panel.",
        fields: &[WIDGET_ID],
    },
    Tool {
        name: "list_widgets",
        about: "List the ids of the widgets that tools made.",
        fields: &[],
    },
    Tool {
        name: "read_events",
        about: "Read what happened in Notch since your last read: answers to your \
                questions, questions that ended without an answer, buttons pressed on \
                widgets, and notices of yours that the user closed.",
        fields: &[Field {
            name: "max",
            kind: Kind::Whole {
                min: 1,
                max: limits::EVENTS_PER_READ_MAX as u64,
            },
            required: false,
            about: "The most events to return. Without it: 20.",
        }],
    },
];

/// The answer to `tools/list`.
pub fn list() -> Value {
    let tools: Vec<Value> = TOOLS
        .iter()
        .map(|tool| {
            let mut entry = Object::new();
            entry.insert("name", tool.name);
            entry.insert("description", tool.about);
            entry.insert("inputSchema", schema::input_schema(tool.fields));
            Value::Object(entry)
        })
        .collect();
    let mut result = Object::new();
    result.insert("tools", tools);
    Value::Object(result)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    UnknownTool,
    /// One sentence about what is wrong with the arguments.
    BadArguments(String),
}

/// Turns a tool call into the request for the panel.
pub fn request(name: &str, arguments: &Object, client: &Client) -> Result<Request, CallError> {
    let tool = TOOLS
        .iter()
        .find(|tool| tool.name == name)
        .ok_or(CallError::UnknownTool)?;
    schema::check(tool.fields, arguments).map_err(CallError::BadArguments)?;
    let client = client.clone();
    let text = |name| schema::text(arguments, name).to_owned();
    Ok(match tool.name {
        "notify" => Request::Notify {
            client,
            title: text("title"),
            body: text("body"),
        },
        "set_status" => Request::Status {
            client,
            state: State::from_code(schema::text(arguments, "state"))
                .ok_or(CallError::UnknownTool)?,
            text: text("text"),
        },
        "ask_user" => Request::Ask {
            client,
            question: text("question"),
            options: schema::texts(arguments, "options"),
            timeout_ms: schema::whole(arguments, "timeout_seconds")
                .map_or(limits::QUESTION_TIMEOUT_DEFAULT_MS, |seconds| {
                    seconds * SECOND_MS
                }),
        },
        "set_widget" => Request::SetWidget {
            client,
            id: text("id"),
            widget: schema::data(arguments, "widget"),
        },
        "remove_widget" => Request::RemoveWidget {
            client,
            id: text("id"),
        },
        "list_widgets" => Request::ListWidgets { client },
        "read_events" => Request::ReadEvents {
            client,
            max: schema::whole(arguments, "max")
                .and_then(|max| u32::try_from(max).ok())
                .unwrap_or(limits::EVENTS_PER_READ_DEFAULT),
        },
        // A tool in the list that nothing here carries out.
        _ => return Err(CallError::UnknownTool),
    })
}

#[cfg(test)]
mod tests;
