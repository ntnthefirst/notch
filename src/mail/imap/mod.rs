//! A small IMAP client, as a state machine: it takes in the bytes that
//! came, says which bytes to send, and tells what it learned. Only the
//! inbox is opened. Nothing in it can send, move or delete a message;
//! the one thing it changes is the mark of a message that was read, and
//! only when the user asks.
//!
//! One command is on its way at a time. When there is nothing left to do
//! it waits for new mail with `IDLE`, or looks now and then when the
//! server cannot do that.

mod command;
mod parse;
mod summary;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use parse::{Reply, Status, Token};
pub use summary::Summary;

use crate::platform::protect::Plain;
use crate::strings::{Lang, Text};
use crate::theme::mail::{ANSWER_MS, BODY_BYTES, LISTED, MAX_WAITING, POLL_MS, RENEW_MS};

/// Why there is no connection to an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The server could not be reached, or the connection broke.
    Unreachable,
    /// Windows does not trust who answers, or the answer is not encrypted.
    Insecure,
    /// The server does not take this name and password.
    Refused,
    /// The server has no time for this account now.
    Busy,
    /// The server said something that makes no sense.
    Odd,
    /// The password on this PC cannot be opened.
    Locked,
}

impl Failure {
    /// A short sentence for the user.
    pub const fn sentence(self, lang: Lang) -> &'static str {
        let text = match self {
            Self::Unreachable => Text::MailUnreachable,
            Self::Insecure => Text::MailInsecure,
            Self::Refused => Text::MailRefused,
            Self::Busy => Text::MailBusy,
            Self::Odd => Text::MailOdd,
            Self::Locked => Text::MailLocked,
        };
        text.get(lang)
    }

    /// Whether trying the same again by itself can help.
    pub const fn can_pass(self) -> bool {
        !matches!(self, Self::Refused | Self::Locked)
    }
}

/// What opens an account.
#[derive(Debug)]
pub enum Credential {
    Password(Plain),
    /// A token of a sign-in with the provider. Nothing makes one yet:
    /// this is where such a sign-in goes.
    Bearer(Plain),
}

/// Who signs in.
#[derive(Debug)]
pub struct Login {
    /// The names to try, one after the other.
    pub users: Vec<String>,
    pub credential: Credential,
}

/// What is asked of the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The text of a message. Fetching it does not mark it as read.
    Read(u32),
    /// Mark it as read.
    Seen(u32),
}

/// What was learned.
pub enum News {
    /// The newest messages, in the order of the server.
    Listed(Vec<Summary>),
    /// A message as it was sent, and whether that is only its start.
    /// `None` when it is gone.
    Message(u32, Option<(Vec<u8>, bool)>),
    Seen(u32),
}

/// A command that is on its way, or waits to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Capability,
    Login,
    Select,
    List,
    Asked(Ask),
    Idle,
    Look,
}

#[derive(Default)]
struct Can {
    idle: bool,
    plain: bool,
}

pub struct Session {
    /// Dropped, and wiped with that, as soon as the server knows us.
    login: Option<Login>,
    /// Which of the names is tried.
    user: usize,
    can: Can,
    buffer: Vec<u8>,
    out: Vec<u8>,
    serial: u32,
    greeted: bool,
    now: Option<Work>,
    waiting: VecDeque<Work>,
    /// When the last command or answer went, in milliseconds.
    since: u64,
    /// The server said go on: to the password, or to waiting.
    went_on: bool,
    /// The waiting for new mail was called off.
    called_off: bool,
    /// How many messages the inbox holds.
    count: u32,
    /// The inbox changed since it was listed.
    stale: bool,
    listing: Vec<Summary>,
    /// The messages of the last list, which are all that can be asked for.
    known: Vec<u32>,
    message: Option<Vec<u8>>,
}

impl Session {
    /// A session over a connection that was just made, at `now`.
    pub fn new(login: Login, now: u64) -> Self {
        let first = [
            Work::Capability,
            Work::Login,
            Work::Capability,
            Work::Select,
            Work::List,
        ];
        Self {
            login: Some(login),
            user: 0,
            can: Can::default(),
            buffer: Vec::new(),
            out: Vec::new(),
            serial: 0,
            greeted: false,
            now: None,
            waiting: first.into(),
            since: now,
            went_on: false,
            called_off: false,
            count: 0,
            stale: false,
            listing: Vec::new(),
            known: Vec::new(),
            message: None,
        }
    }

    /// What has to be sent now. It can hold the password: whoever takes it
    /// drops it as soon as it is gone, which wipes it.
    pub fn outgoing(&mut self) -> Option<Plain> {
        (!self.out.is_empty()).then(|| Plain::from(std::mem::take(&mut self.out)))
    }

    /// When [`Session::expired`] is due if nothing comes before.
    pub fn due(&self) -> u64 {
        let wait = match self.now {
            Some(Work::Idle) if self.went_on && !self.called_off => RENEW_MS,
            None if self.greeted => POLL_MS,
            _ => ANSWER_MS,
        };
        self.since.saturating_add(wait)
    }

    /// The time of [`Session::due`] has come.
    pub fn expired(&mut self, now: u64) -> Result<(), Failure> {
        match self.now {
            Some(Work::Idle) if self.went_on && !self.called_off => self.call_off(now),
            None if self.greeted => {
                self.waiting.push_back(Work::Look);
                self.next(now);
            }
            _ => return Err(Failure::Unreachable),
        }
        Ok(())
    }

    /// Asks for something, as soon as there is time.
    pub fn ask(&mut self, ask: Ask, now: u64) {
        let (Ask::Read(uid) | Ask::Seen(uid)) = ask;
        let work = Work::Asked(ask);
        let known = self.known.contains(&uid);
        if !known || self.waiting.contains(&work) || self.waiting.len() >= MAX_WAITING {
            return;
        }
        self.waiting.push_back(work);
        match self.now {
            Some(Work::Idle) if self.went_on && !self.called_off => self.call_off(now),
            None => self.next(now),
            _ => {}
        }
    }

    /// Takes in what came.
    pub fn take(&mut self, bytes: &[u8], now: u64) -> Result<Vec<News>, Failure> {
        self.buffer.extend_from_slice(bytes);
        let mut news = Vec::new();
        while let Some(length) = parse::first_reply(&self.buffer).map_err(|_| Failure::Odd)? {
            let answer: Vec<u8> = self.buffer.drain(..length).collect();
            let reply = parse::reply(&answer).map_err(|_| Failure::Odd)?;
            if self.now != Some(Work::Idle) {
                self.since = now;
            }
            self.replied(reply, now, &mut news)?;
        }
        Ok(news)
    }

    fn replied(&mut self, reply: Reply, now: u64, news: &mut Vec<News>) -> Result<(), Failure> {
        match reply {
            Reply::GoOn => self.go_on(now),
            Reply::Says(Status::Bye) => return Err(Failure::Unreachable),
            Reply::Says(status) if !self.greeted => {
                if !matches!(status, Status::Ok | Status::PreAuth) {
                    return Err(Failure::Busy);
                }
                self.greeted = true;
                self.next(now);
            }
            Reply::Says(_) => {}
            Reply::Capability(text) => {
                let has = |name: &str| text.split(' ').any(|word| word == name);
                self.can = Can {
                    idle: has("IDLE"),
                    plain: has("AUTH=PLAIN"),
                };
            }
            Reply::Data(tokens) => self.data(&tokens, now),
            Reply::Done { tag, status, text } => {
                if self.now.is_none() || tag != self.tag() {
                    return Err(Failure::Odd);
                }
                self.done(status, &text, news)?;
                self.next(now);
            }
        }
        Ok(())
    }

    /// The server wants the rest of a command.
    fn go_on(&mut self, now: u64) {
        self.since = now;
        match self.now {
            Some(Work::Login) => {
                // Asked a second time it only wants to say why not.
                if !self.went_on {
                    let proof = Plain::from(self.proof());
                    self.out.extend_from_slice(&proof);
                }
                self.out.extend_from_slice(b"\r\n");
                self.went_on = true;
            }
            Some(Work::Idle) => {
                self.went_on = true;
                if self.stale || !self.waiting.is_empty() {
                    self.call_off(now);
                }
            }
            _ => {}
        }
    }

    fn data(&mut self, tokens: &[Token], now: u64) {
        let [number, name, rest @ ..] = tokens else {
            return;
        };
        let Some(number) = number.number() else {
            return;
        };
        if name.is("EXISTS") {
            self.stale |= self.count != number;
            self.count = number;
        } else if name.is("EXPUNGE") {
            self.count = self.count.saturating_sub(1);
            self.stale = true;
        } else if name.is("FETCH") {
            self.fetched(rest.first().map_or(&[], Token::list));
        }
        if self.stale && self.now == Some(Work::Idle) && self.went_on && !self.called_off {
            self.call_off(now);
        }
    }

    fn fetched(&mut self, items: &[Token]) {
        match self.now {
            Some(Work::List) if self.listing.len() < LISTED as usize => {
                self.listing.extend(summary::read(items));
            }
            Some(Work::List) => {}
            Some(Work::Asked(Ask::Read(uid))) => {
                let same = summary::value(items, "UID").and_then(Token::number) == Some(uid);
                let text = items.chunks_exact(2).find(|pair| {
                    let name = pair[0].bytes().to_ascii_uppercase();
                    name.starts_with(b"BODY[]")
                });
                match text {
                    Some(pair) if same => self.message = Some(pair[1].bytes().to_vec()),
                    _ => self.stale = true,
                }
            }
            // The server repeats the mark that was just set.
            Some(Work::Asked(Ask::Seen(_))) => {}
            // It was read, or the mark taken away, in another program.
            _ => self.stale = true,
        }
    }

    /// The command that was on its way is done.
    fn done(&mut self, status: Status, text: &str, news: &mut Vec<News>) -> Result<(), Failure> {
        let went_on = std::mem::take(&mut self.went_on);
        self.called_off = false;
        let fine = status == Status::Ok;
        match self.now.take() {
            Some(Work::Login) if fine => self.login = None,
            Some(Work::Login) => self.refused(text)?,
            Some(Work::Select) if !fine => return Err(Failure::Odd),
            Some(Work::List) => {
                let listing = std::mem::take(&mut self.listing);
                if !fine {
                    return Err(Failure::Odd);
                }
                self.known = listing.iter().map(|message| message.uid).collect();
                news.push(News::Listed(listing));
            }
            Some(Work::Asked(Ask::Read(uid))) => {
                let message = self.message.take();
                let whole = |bytes: Vec<u8>| {
                    let cut = bytes.len() >= BODY_BYTES;
                    (bytes, cut)
                };
                news.push(News::Message(uid, message.map(whole)));
            }
            Some(Work::Asked(Ask::Seen(uid))) if fine => news.push(News::Seen(uid)),
            // It says it can wait, but it cannot.
            Some(Work::Idle) if !fine || !went_on => self.can.idle = false,
            _ => {}
        }
        Ok(())
    }

    /// The server did not let us in.
    fn refused(&mut self, text: &str) -> Result<(), Failure> {
        let text = text.to_ascii_uppercase();
        let passing = ["[UNAVAILABLE]", "[INUSE]", "[LIMIT]"];
        if passing.iter().any(|code| text.contains(code)) {
            return Err(Failure::Busy);
        }
        self.user += 1;
        let more = self
            .login
            .as_ref()
            .is_some_and(|login| self.user < login.users.len());
        if !more {
            self.login = None;
            return Err(Failure::Refused);
        }
        self.waiting.push_front(Work::Login);
        Ok(())
    }

    fn tag(&self) -> String {
        format!("N{}", self.serial)
    }

    /// Ends the waiting for new mail, to do something else.
    fn call_off(&mut self, now: u64) {
        self.out.extend_from_slice(b"DONE\r\n");
        self.called_off = true;
        self.since = now;
    }

    /// Sends the next command when none is on its way.
    fn next(&mut self, now: u64) {
        if self.now.is_some() || !self.greeted {
            return;
        }
        let work = self.waiting.pop_front().or_else(|| {
            let list = self.stale.then_some(Work::List);
            list.or(self.can.idle.then_some(Work::Idle))
        });
        self.since = now;
        let Some(work) = work else {
            return;
        };
        if work == Work::List {
            self.stale = false;
            self.listing.clear();
        }
        self.serial += 1;
        self.now = Some(work);
        let command = Plain::from(self.command(work));
        self.out.extend_from_slice(self.tag().as_bytes());
        self.out.push(b' ');
        self.out.extend_from_slice(&command);
        self.out.extend_from_slice(b"\r\n");
    }
}
