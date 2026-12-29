//! The helper's end of the link: connect, say one thing, hear the answer.

use std::time::{Duration, Instant};

use super::{IpcError, Request, Response, Timed, frame};
use crate::platform::pipe::{self, Pipe};
use crate::theme::ai as limits;

/// An open connection to the panel.
#[derive(Debug)]
pub struct Link {
    pipe: Pipe,
}

/// Connects to the panel at `endpoint`. Fails at once with
/// [`IpcError::NoPanel`] when none is running; waits until `deadline` at
/// most when the panel is busy with another helper.
pub fn open(endpoint: &str, deadline: Instant) -> Result<Link, IpcError> {
    let left = deadline.saturating_duration_since(Instant::now());
    Ok(Link {
        pipe: pipe::connect(endpoint, left)?,
    })
}

impl Link {
    pub fn send(&self, request: &Request, deadline: Instant) -> Result<(), IpcError> {
        let mut stream = Timed::new(&self.pipe, deadline);
        Ok(frame::write(&mut stream, &request.to_bytes())?)
    }

    pub fn receive(&self, deadline: Instant) -> Result<Response, IpcError> {
        let bytes = frame::read(&mut Timed::new(&self.pipe, deadline))?;
        Response::from_bytes(&bytes).ok_or(IpcError::Broken)
    }
}

/// Sends one request and waits for its answer, each within the time the
/// MCP server allows the panel.
pub fn call(endpoint: &str, request: &Request) -> Result<Response, IpcError> {
    let connect_by = Instant::now() + Duration::from_millis(limits::PANEL_CONNECT_MS);
    let link = open(endpoint, connect_by)?;
    let answer_by = Instant::now() + Duration::from_millis(limits::PANEL_IO_MS);
    link.send(request, answer_by)?;
    link.receive(answer_by)
}
