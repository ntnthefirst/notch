//! The panel's end of the link.
//!
//! A thread of its own takes one helper at a time: it reads the request,
//! has it answered, writes the answer and lets the helper go. The answer
//! comes from a callback. [`forward`] makes one that hands each request to
//! another thread, which is how a window thread takes part without ever
//! waiting on a pipe itself.

use std::io::Read;
use std::sync::mpsc::{self, Sender, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{IpcError, Request, Response, Timed, frame};
use crate::platform::pipe::{self, Listener, Pipe, PipeError, Stopper};
use crate::theme::ai as limits;

/// Said to a helper whose message was not a request.
pub const NOT_A_REQUEST: &str = "Notch did not understand the request.";
/// Said when the panel's own thread did not get to a request in time.
pub const NO_TIME: &str = "Notch is busy. Try again.";

/// After a failed wait for a helper, the pause before the next one, so
/// that an error that keeps coming back cannot spin the thread.
const RETRY: Duration = Duration::from_millis(200);

/// Takes the pipe at `endpoint` for this process. Fails with
/// [`IpcError::Foreign`] when someone already serves it.
pub fn listen(endpoint: &str) -> Result<Listener, IpcError> {
    Ok(pipe::listen(endpoint)?)
}

/// The running server. Dropping it stops the thread and frees the pipe.
#[derive(Debug)]
pub struct Server {
    stopper: Stopper,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// Serves `listener` on a new thread. `answer` runs on that thread,
    /// once for every request that could be read.
    pub fn spawn(
        listener: Listener,
        answer: impl FnMut(Request) -> Response + Send + 'static,
    ) -> Result<Self, IpcError> {
        let stopper = listener.stopper()?;
        let thread = thread::Builder::new()
            .name("notch-ipc".to_owned())
            .spawn(move || serve(&listener, answer))
            .map_err(|_| IpcError::Broken)?;
        Ok(Self {
            stopper,
            thread: Some(thread),
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopper.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn serve(listener: &Listener, mut answer: impl FnMut(Request) -> Response) {
    loop {
        match listener.accept() {
            Ok(connected) => converse(connected.pipe(), &mut answer),
            Err(PipeError::Stopped) => return,
            Err(_) => {
                if listener.stopped(RETRY) {
                    return;
                }
            }
        }
    }
}

/// Serves one helper. Whatever it does wrong ends its turn, quietly.
fn converse(pipe: &Pipe, answer: &mut impl FnMut(Request) -> Response) {
    let patience = Duration::from_millis(limits::SERVER_IO_MS);
    let Ok(bytes) = frame::read(&mut Timed::new(pipe, Instant::now() + patience)) else {
        return;
    };
    let response = match Request::from_bytes(&bytes) {
        Some(request) if request.wants_answer() => answer(request),
        Some(report) => {
            answer(report);
            return;
        }
        None => Response::Refused(NOT_A_REQUEST.to_owned()),
    };
    let mut bytes = response.to_bytes();
    if bytes.len() > limits::FRAME_MAX_BYTES {
        bytes = Response::Refused(IpcError::TooLarge.sentence().to_owned()).to_bytes();
    }
    let mut stream = Timed::new(pipe, Instant::now() + patience);
    if frame::write(&mut stream, &bytes).is_ok() {
        // Letting go of the pipe throws away what the helper has not read
        // yet. So wait until it hangs up, or has had its time.
        let _ = stream.read(&mut [0_u8; 1]);
    }
}

/// A request on its way to another thread, with the way back.
#[derive(Debug)]
pub struct Call {
    pub request: Request,
    reply: SyncSender<Response>,
}

impl Call {
    pub fn answer(self, response: Response) {
        // The server may have stopped waiting; then nobody is listening.
        let _ = self.reply.send(response);
    }
}

/// An `answer` for [`Server::spawn`] that has another thread do the work.
/// Each request goes into `calls`, then `wake` runs, for instance to post
/// a message to a window, and the server waits a bounded time for
/// [`Call::answer`].
pub fn forward(
    calls: Sender<Call>,
    wake: impl Fn() + Send + 'static,
) -> impl FnMut(Request) -> Response + Send + 'static {
    move |request| {
        let (reply, answered) = mpsc::sync_channel(1);
        if calls.send(Call { request, reply }).is_err() {
            return Response::Refused(NO_TIME.to_owned());
        }
        wake();
        answered
            .recv_timeout(Duration::from_millis(limits::SERVER_ANSWER_MS))
            .unwrap_or_else(|_| Response::Refused(NO_TIME.to_owned()))
    }
}
