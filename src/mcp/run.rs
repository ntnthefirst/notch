//! Running the MCP server on real streams: lines from the client in,
//! lines out, and the panel on the other side of a pipe.
//!
//! One thread does all of it. A second one only reads stdin, because a
//! question that waits for the user has to keep asking the panel about it
//! while the client stays silent.

use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::lines::{Line, Lines};
use super::rpc::{self, Id};
use super::server::{PanelCall, Server, Settled, Step, Waiting};
use crate::ipc::{self, IpcError, Request, Response};
use crate::profile::Profile;
use crate::theme::ai as limits;

/// The way to the panel.
pub trait Panel {
    fn call(&mut self, request: &Request) -> Result<Response, IpcError>;
}

impl<F: FnMut(&Request) -> Result<Response, IpcError>> Panel for F {
    fn call(&mut self, request: &Request) -> Result<Response, IpcError> {
        self(request)
    }
}

/// Serves the client on stdin and stdout until it hangs up.
pub fn run(profile: &Profile) {
    let (sender, lines) = mpsc::sync_channel(limits::MCP_LINES_QUEUED);
    let reader = thread::Builder::new()
        .name("notch-mcp-stdin".to_owned())
        .spawn(move || {
            let mut reader = Lines::new(io::stdin().lock(), limits::MCP_LINE_MAX_BYTES);
            while let Some(line) = reader.next_line() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
    if reader.is_err() {
        return;
    }
    let endpoint = ipc::endpoint(profile);
    let mut panel = |request: &Request| ipc::client::call(&endpoint, request);
    let started = Instant::now();
    let now_ms = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    serve(
        &lines,
        &mut io::stdout().lock(),
        &mut panel,
        Server::new(client_id(), working_folder()),
        Duration::from_millis(limits::ASK_POLL_MS),
        now_ms,
    );
}

/// A name for this process that no other helper has now.
fn client_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    format!("mcp-{}-{nanos:x}", std::process::id())
}

/// The folder the client started this process in: its project.
fn working_folder() -> String {
    std::env::current_dir()
        .ok()
        .and_then(|folder| folder.to_str().map(str::to_owned))
        .filter(|folder| folder.chars().count() <= limits::CWD_MAX_CHARS)
        .unwrap_or_default()
}

/// Serves until `lines` ends or `out` breaks. `poll` is how often an open
/// question is asked about.
pub fn serve(
    lines: &Receiver<Line>,
    out: &mut impl Write,
    panel: &mut impl Panel,
    server: Server,
    poll: Duration,
    now_ms: impl Fn() -> u64,
) {
    let mut session = Session {
        out,
        panel,
        server,
        now_ms,
        waiting: Vec::new(),
        poll,
        due: Instant::now(),
    };
    while session.turn(lines).is_ok() {}
    session.close();
}

/// Why the loop ends: the client hung up or cannot be written to.
struct Over;

struct Session<'a, O, P, C> {
    out: &'a mut O,
    panel: &'a mut P,
    server: Server,
    now_ms: C,
    /// The questions that are with the user.
    waiting: Vec<Waiting>,
    poll: Duration,
    /// When to ask about the open questions again.
    due: Instant,
}

impl<O: Write, P: Panel, C: Fn() -> u64> Session<'_, O, P, C> {
    /// Waits for a line or for the next poll, and deals with it.
    fn turn(&mut self, lines: &Receiver<Line>) -> Result<(), Over> {
        let line = if self.waiting.is_empty() {
            lines.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            lines.recv_timeout(self.due.saturating_duration_since(Instant::now()))
        };
        match line {
            Ok(Line::Message(line)) => {
                let step = self.server.handle_line(&line);
                self.follow(step)?;
            }
            Ok(Line::TooLong) => self.write(Server::too_long())?,
            Ok(Line::Garbled) => {
                let message = "The message is not UTF-8.";
                self.write(rpc::error(None, rpc::PARSE_ERROR, message))?;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Over),
        }
        // Also after a line, so that a talkative client cannot keep the
        // questions from being asked about.
        if !self.waiting.is_empty() && Instant::now() >= self.due {
            self.ask_again()?;
        }
        Ok(())
    }

    fn follow(&mut self, step: Step) -> Result<(), Over> {
        match step {
            Step::Silent => Ok(()),
            Step::Reply(line) => self.write(line),
            Step::Call(call) => self.call(call),
            Step::Cancelled(id) => {
                self.cancel(&id);
                Ok(())
            }
        }
    }

    fn call(&mut self, call: PanelCall) -> Result<(), Over> {
        let answer = self.panel.call(call.request());
        match call.settle(answer, (self.now_ms)()) {
            Settled::Reply(line) => self.write(line),
            Settled::Wait(waiting) => {
                if self.waiting.is_empty() {
                    self.due = Instant::now() + self.poll;
                }
                self.waiting.push(waiting);
                Ok(())
            }
        }
    }

    /// The client gave up on a request. Only a question can still be open;
    /// it goes away, and a cancelled request gets no answer.
    fn cancel(&mut self, id: &Id) {
        if let Some(at) = self.waiting.iter().position(|waiting| waiting.id() == id) {
            let waiting = self.waiting.swap_remove(at);
            let _ = self.panel.call(&waiting.withdraw());
        }
    }

    fn ask_again(&mut self) -> Result<(), Over> {
        self.due = Instant::now() + self.poll;
        let mut still = Vec::new();
        let mut result = Ok(());
        for mut waiting in std::mem::take(&mut self.waiting) {
            let answer = self.panel.call(&waiting.poll());
            match waiting.heard(answer, (self.now_ms)()) {
                None => still.push(waiting),
                Some(ended) => {
                    if ended.withdraw {
                        let _ = self.panel.call(&waiting.withdraw());
                    }
                    result = result.and(self.write(ended.reply));
                }
            }
        }
        self.waiting = still;
        result
    }

    fn write(&mut self, mut line: String) -> Result<(), Over> {
        line.push('\n');
        self.out
            .write_all(line.as_bytes())
            .and_then(|()| self.out.flush())
            .map_err(|_| Over)
    }

    /// The client is gone: nobody waits for its questions any more.
    fn close(mut self) {
        for waiting in std::mem::take(&mut self.waiting) {
            let _ = self.panel.call(&waiting.withdraw());
        }
        if let Some(goodbye) = self.server.goodbye() {
            let _ = self.panel.call(&goodbye);
        }
    }
}

#[cfg(test)]
mod tests;
