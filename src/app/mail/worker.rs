//! The connection of one account, on a thread of its own. It lasts for
//! one connection: whether and when there is a next one is for the app to
//! say. It sleeps until the server or the app has something to say.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use crate::mail::account::Account;
use crate::mail::body::{self, Body};
use crate::mail::imap::{Ask, News, Session};
use crate::mail::port::{Dial, Heard};
use crate::mail::{Failure, Summary};

/// Tells the owner, from any thread, that there is news.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What a worker tells.
pub(super) enum Told {
    Listed(Vec<Summary>),
    /// The text of a message, or `None` when it is gone.
    Message(u32, Option<Body>),
    Seen(u32),
    /// The connection is over, and so is the worker.
    Left(Failure),
}

/// What was told and not read yet, each with the connection it is from.
#[derive(Default)]
pub(super) struct Letterbox(Mutex<Vec<(u64, Told)>>);

impl Letterbox {
    fn put(&self, run: u64, told: Told) {
        let mut letters = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        letters.push((run, told));
    }

    pub(super) fn empty(&self) -> Vec<(u64, Told)> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// What reaches the thread.
enum In {
    Heard(Heard),
    Ask(Ask),
    Stop,
}

/// The app's end of the thread. Dropping it ends the connection.
pub(super) struct Worker {
    to: Sender<In>,
}

impl Worker {
    /// Starts the thread. What it tells comes with `run`, so that the app
    /// knows the news of a connection it has already left.
    pub(super) fn start(
        account: Account,
        dial: Arc<dyn Dial>,
        run: u64,
        news: Weak<Letterbox>,
        wake: Wake,
    ) -> Option<Self> {
        let (to, from) = mpsc::channel();
        let hear = to.clone();
        let tell = move |told| {
            // Nobody is left to tell when the app is closing.
            if let Some(news) = news.upgrade() {
                news.put(run, told);
                wake();
            }
        };
        let work = move || {
            if let Err(failure) = connection(&account, &*dial, hear, &from, &tell) {
                tell(Told::Left(failure));
            }
        };
        let thread = thread::Builder::new().name("mail".to_owned());
        thread.spawn(work).ok().map(|_| Self { to })
    }

    pub(super) fn ask(&self, ask: Ask) {
        // A thread that just ended says so by itself.
        let _ = self.to.send(In::Ask(ask));
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.to.send(In::Stop);
    }
}

/// Keeps one connection for as long as it lasts. Ends well only when the
/// app does not want it any more.
fn connection(
    account: &Account,
    dial: &dyn Dial,
    hear: Sender<In>,
    from: &Receiver<In>,
    tell: &impl Fn(Told),
) -> Result<(), Failure> {
    let heard = move |what| {
        let _ = hear.send(In::Heard(what));
    };
    let mut wire = dial.dial(&account.server, Box::new(heard))?;
    // Opened only now, and wiped as soon as the server knows us.
    let login = account.login().ok_or(Failure::Locked)?;
    let began = Instant::now();
    let now = || u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut session = Session::new(login, now());
    wire.listen()?;
    loop {
        if let Some(bytes) = session.outgoing() {
            wire.send(&bytes)?;
        }
        let wait = session.due().saturating_sub(now());
        match from.recv_timeout(Duration::from_millis(wait)) {
            Ok(In::Heard(Heard::Bytes(bytes))) => {
                for news in session.take(&bytes, now())? {
                    tell(told(news));
                }
                wire.listen()?;
            }
            Ok(In::Heard(Heard::Closed)) => return Err(Failure::Unreachable),
            Ok(In::Ask(ask)) => session.ask(ask, now()),
            Ok(In::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => session.expired(now())?,
        }
    }
}

/// Reading a message takes a while, so it happens here and not on the
/// thread that draws.
fn told(news: News) -> Told {
    match news {
        News::Listed(list) => Told::Listed(list),
        News::Seen(uid) => Told::Seen(uid),
        News::Message(uid, message) => {
            Told::Message(uid, message.map(|(text, cut)| body::read(&text, cut)))
        }
    }
}
