//! The MCP server as a state machine: a line in, a step out.
//!
//! Nothing here reads, writes or waits. A tool call comes out as a
//! [`PanelCall`]: the request to send to the panel. The caller sends it
//! and hands the panel's answer back, and gets the line to write or, for a
//! question, a [`Waiting`] to ask about again later.

use super::answer::{self, ToolResult};
use super::rpc::{self, Id, Incoming};
use super::tools::{self, CallError};
use crate::ai::Tool;
use crate::ai::hub::{Client, NoAnswer, Outcome};
use crate::ipc::{IpcError, Request, Response};
use crate::json::{Object, Value};
use crate::theme::ai as limits;

/// The protocol versions this server speaks, newest first.
pub const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Notch is a small panel on the user's Windows desktop. Use set_status \
     to show what you are working on, notify for a short notice, and ask_user when you need the \
     user to decide something. A question that gets no answer is never consent.";

/// What to do after a line from the client.
#[derive(Debug)]
pub enum Step {
    /// Nothing.
    Silent,
    /// Write this line.
    Reply(String),
    /// Send this to the panel and hand the answer to [`PanelCall::settle`].
    Call(PanelCall),
    /// The client no longer wants the answer to this request.
    Cancelled(Id),
}

#[derive(Debug)]
pub struct Server {
    client: Client,
    /// Where this process was started; the project of most tools.
    cwd: String,
    ready: bool,
}

impl Server {
    /// `client_id` names this process to the panel and has to be unique
    /// among the helpers that run now.
    pub fn new(client_id: String, cwd: String) -> Self {
        Self {
            client: Client {
                id: client_id,
                tool: None,
                cwd: cwd.clone(),
            },
            cwd,
            ready: false,
        }
    }

    pub fn handle_line(&mut self, line: &str) -> Step {
        match rpc::read(line) {
            Incoming::Request { id, method, params } => self.request(id, &method, &params),
            Incoming::Notification { method, params } => Self::notification(&method, &params),
            Incoming::Ignored => Step::Silent,
            Incoming::Invalid { id, code, message } => {
                Step::Reply(rpc::error(id.as_ref(), code, message))
            }
        }
    }

    /// The line that answers a line too long to read.
    pub fn too_long() -> String {
        rpc::error(None, rpc::PARSE_ERROR, "The message is too long.")
    }

    /// What to tell the panel when the client is gone. Nothing when the
    /// client never got as far as saying who it is.
    pub fn goodbye(&self) -> Option<Request> {
        self.ready.then(|| Request::Bye {
            client: self.client.clone(),
        })
    }

    fn request(&mut self, id: Id, method: &str, params: &Object) -> Step {
        let refuse = |code, message| Step::Reply(rpc::error(Some(&id), code, message));
        match method {
            "initialize" => self.initialize(&id, params),
            "ping" => Step::Reply(rpc::result(&id, Value::Object(Object::new()))),
            "tools/list" | "tools/call" if !self.ready => {
                refuse(rpc::NOT_INITIALIZED, "Send initialize first.")
            }
            "tools/list" => Step::Reply(rpc::result(&id, tools::list())),
            "tools/call" => self.call(id, params),
            _ => refuse(rpc::METHOD_NOT_FOUND, "Notch has no such method."),
        }
    }

    fn initialize(&mut self, id: &Id, params: &Object) -> Step {
        let Some(asked) = params.get("protocolVersion").and_then(Value::as_str) else {
            let message = "initialize needs a protocolVersion.";
            return Step::Reply(rpc::error(Some(id), rpc::INVALID_PARAMS, message));
        };
        // A version this server does not know is answered with its newest;
        // the client then decides whether it can live with that.
        let version = PROTOCOLS
            .into_iter()
            .find(|known| *known == asked)
            .unwrap_or(PROTOCOLS[0]);
        let name = params
            .get("clientInfo")
            .and_then(|info| info.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("");
        self.client.tool = Tool::from_client_name(name);
        // The desktop app starts its servers in a folder of its own, which
        // is nobody's project.
        self.client.cwd = match self.client.tool {
            Some(Tool::ClaudeDesktop) => String::new(),
            _ => self.cwd.clone(),
        };
        self.ready = true;

        let mut capabilities = Object::new();
        capabilities.insert("tools", Object::new());
        let mut info = Object::new();
        info.insert("name", "notch");
        info.insert("version", env!("CARGO_PKG_VERSION"));
        let mut result = Object::new();
        result.insert("protocolVersion", version);
        result.insert("capabilities", capabilities);
        result.insert("serverInfo", info);
        result.insert("instructions", INSTRUCTIONS);
        Step::Reply(rpc::result(id, Value::Object(result)))
    }

    fn call(&self, id: Id, params: &Object) -> Step {
        let refuse = |message| Step::Reply(rpc::error(Some(&id), rpc::INVALID_PARAMS, message));
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return refuse("tools/call needs the name of a tool.");
        };
        let none = Object::new();
        let arguments = match params.get("arguments") {
            None => &none,
            Some(Value::Object(arguments)) => arguments,
            Some(_) => return refuse("The arguments of a tool are an object."),
        };
        match tools::request(name, arguments, &self.client) {
            Ok(request) => Step::Call(PanelCall { id, request }),
            Err(CallError::UnknownTool) => refuse("Notch has no tool by that name."),
            Err(CallError::BadArguments(why)) => {
                Step::Reply(rpc::result(&id, ToolResult::failed(why).to_json()))
            }
        }
    }

    fn notification(method: &str, params: &Object) -> Step {
        if method != "notifications/cancelled" {
            return Step::Silent;
        }
        match params.get("requestId").and_then(Id::from_json) {
            Some(id) => Step::Cancelled(id),
            None => Step::Silent,
        }
    }
}

/// A tool call on its way to the panel.
#[derive(Debug)]
pub struct PanelCall {
    id: Id,
    request: Request,
}

/// What follows from the panel's answer to a tool call.
#[derive(Debug)]
pub enum Settled {
    /// Write this line; the call is over.
    Reply(String),
    /// The question is put to the user. Ask about it again later.
    Wait(Waiting),
}

impl PanelCall {
    pub const fn request(&self) -> &Request {
        &self.request
    }

    pub fn settle(self, answer: Result<Response, IpcError>, now_ms: u64) -> Settled {
        let result = match (answer, self.request) {
            (
                Ok(Response::Asked { question }),
                Request::Ask {
                    client, timeout_ms, ..
                },
            ) => {
                return Settled::Wait(Waiting {
                    id: self.id,
                    client,
                    question,
                    until_ms: now_ms + timeout_ms + limits::ASK_GRACE_MS,
                    misses: 0,
                });
            }
            (Ok(response), _) => answer::of(&response),
            (Err(error), _) => answer::unreachable(error),
        };
        Settled::Reply(rpc::result(&self.id, result.to_json()))
    }
}

/// A question that is with the user.
#[derive(Debug)]
pub struct Waiting {
    id: Id,
    client: Client,
    question: u64,
    /// When this process stops waiting, whatever the panel says.
    until_ms: u64,
    /// Polls in a row that got no answer from the panel.
    misses: u32,
}

/// The end of a wait.
#[derive(Debug, PartialEq, Eq)]
pub struct Ended {
    /// The line to write.
    pub reply: String,
    /// True when the panel still holds the question and has to be told
    /// that nobody is waiting for it any more.
    pub withdraw: bool,
}

impl Waiting {
    pub const fn id(&self) -> &Id {
        &self.id
    }

    /// The request that asks the panel where the question stands.
    pub fn poll(&self) -> Request {
        Request::Outcome {
            client: self.client.clone(),
            question: self.question,
        }
    }

    /// The request that takes the question back.
    pub fn withdraw(&self) -> Request {
        Request::Withdraw {
            client: self.client.clone(),
            question: self.question,
        }
    }

    /// Takes the panel's answer to a poll. Gives the end of the wait, or
    /// nothing while the question is still open.
    pub fn heard(&mut self, answer: Result<Response, IpcError>, now_ms: u64) -> Option<Ended> {
        let overdue = now_ms >= self.until_ms;
        let (result, withdraw) = match answer {
            Ok(Response::Outcome(Outcome::Pending)) => {
                self.misses = 0;
                if !overdue {
                    return None;
                }
                (answer::no_answer(NoAnswer::TimedOut), true)
            }
            Ok(response) => (answer::of(&response), false),
            // The panel is busy for a moment; that is not an answer.
            Err(IpcError::TimedOut | IpcError::Broken)
                if !overdue && self.misses < limits::ASK_MISSES_MAX =>
            {
                self.misses += 1;
                return None;
            }
            // The panel is gone, and the question with it.
            Err(_) => (answer::no_answer(NoAnswer::Lost), false),
        };
        Some(Ended {
            reply: rpc::result(&self.id, result.to_json()),
            withdraw,
        })
    }
}

#[cfg(test)]
mod tests;
