//! What the helper processes and the panel say to each other.
//!
//! Each message is one JSON object in one frame. A helper sends a
//! [`Request`]; the panel sends back a [`Response`], except to hooks, which
//! do not wait for one.
//!
//! Most requests come from the AI side. [`Request::Files`] does not: it
//! carries files from Explorer, and [`crate::handover`] takes it.
//!
//! Reading is strict. Whatever is on the other end runs as the same user
//! but is otherwise not trusted: a message that is not exactly a known
//! request is turned down as a whole, and what it carries is cut to size
//! by the hub before it is kept.

mod fields;
mod request;
mod response;

use crate::ai::hub::{Batch, Client, Outcome, SessionReport, State};
use crate::json::Value;
use crate::shelf::targets::Target;

/// The version of this message format. Both ends come from the same
/// program file, so a different number means a stale helper or panel.
pub const VERSION: u64 = 1;

/// What a helper process asks of the panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// A hook reports where a session stands. Gets no answer.
    Session(SessionReport),
    Notify {
        client: Client,
        title: String,
        body: String,
    },
    Status {
        client: Client,
        state: State,
        text: String,
    },
    Ask {
        client: Client,
        question: String,
        options: Vec<String>,
        timeout_ms: u64,
    },
    /// How does this question of mine stand?
    Outcome {
        client: Client,
        question: u64,
    },
    /// I take this question of mine back.
    Withdraw {
        client: Client,
        question: u64,
    },
    SetWidget {
        client: Client,
        id: String,
        widget: Value,
    },
    RemoveWidget {
        client: Client,
        id: String,
    },
    ListWidgets {
        client: Client,
    },
    ReadEvents {
        client: Client,
        max: u32,
    },
    /// The client's process is about to end.
    Bye {
        client: Client,
    },
    /// Files from Explorer or a command line, and what to do with them.
    /// They come as whole paths. Not from an AI tool, so without a client.
    Files {
        action: Target,
        files: Vec<String>,
    },
}

impl Request {
    pub fn to_bytes(&self) -> Vec<u8> {
        fields::bytes(request::encode(self))
    }

    /// Reads a request. Anything that is not exactly one gives nothing.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        request::decode(&fields::open(bytes)?)
    }

    /// Whether the sender waits for an answer. A hook does not: it has to
    /// be gone before anyone could notice it.
    pub const fn wants_answer(&self) -> bool {
        !matches!(self, Self::Session(_))
    }
}

/// What the panel answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Response {
    /// Done, and there is nothing more to say.
    Done,
    /// The notice is on show under this number.
    Shown {
        notice: u64,
    },
    /// The question is put to the user under this number.
    Asked {
        question: u64,
    },
    Outcome(Outcome),
    /// The names of the widgets.
    Widgets(Vec<String>),
    Events(Batch),
    /// The panel took this many files.
    Taken {
        files: u64,
    },
    /// The panel will not do it. The sentence is for the tool that asked.
    Refused(String),
}

impl Response {
    pub fn to_bytes(&self) -> Vec<u8> {
        fields::bytes(response::encode(self))
    }

    /// Reads a response. Anything that is not exactly one gives nothing.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        response::decode(&fields::open(bytes)?)
    }
}

#[cfg(test)]
mod tests;
