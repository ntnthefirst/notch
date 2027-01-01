//! `notch.exe --mcp`: an MCP server on stdin and stdout, through which the
//! user's AI tools show things in the panel and ask the user questions.
//!
//! The process is short and holds no state of its own: every tool call
//! becomes one request to the running panel over [`crate::ipc`]. Without a
//! panel the tools answer with a clear error.
//!
//! [`tools`] is everything a tool can do. [`server`] is the protocol as a
//! state machine without any input or output, [`run`] puts it on the real
//! streams. [`http`] is the same protocol over an address on this PC, served
//! by the running panel itself.

pub mod answer;
pub mod http;
pub mod lines;
pub mod rpc;
pub mod run;
pub mod schema;
pub mod server;
pub mod tools;
