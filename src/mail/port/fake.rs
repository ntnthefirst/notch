//! A mail server in memory. It speaks as much IMAP as the app asks for,
//! lets one password in, and contacts nobody.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Dial, Hear, Heard, Wire};
use crate::mail::Failure;

/// A message in the inbox of the server.
#[derive(Clone)]
pub struct FakeMail {
    pub uid: u32,
    pub seen: bool,
    pub from: String,
    pub subject: String,
    /// As `24-Sep-2025 14:32:00 +0200`.
    pub received: String,
    /// The whole message, with lines that end in `\r\n`.
    pub text: String,
}

struct Server {
    password: String,
    mail: Vec<FakeMail>,
    fails: Option<Failure>,
    /// The servers that were asked for.
    dialled: Vec<String>,
    /// The commands that came, without what was behind them: a password
    /// stays out of it.
    commands: Vec<String>,
    lines: Vec<Arc<Line>>,
}

/// One connection, as the server sees it.
struct Line {
    hear: Hear,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    out: Vec<u8>,
    listens: bool,
    closed: bool,
    /// The command the client can end with `DONE`.
    idles: Option<String>,
}

/// A copy is the same server.
#[derive(Clone)]
pub struct FakeDial(Arc<Mutex<Server>>);

impl Default for FakeDial {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Server {
            password: "geheim".to_owned(),
            mail: Vec::new(),
            fails: None,
            dialled: Vec::new(),
            commands: Vec::new(),
            lines: Vec::new(),
        })))
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Line {
    fn say(&self, text: &str) {
        lock(&self.state).out.extend_from_slice(text.as_bytes());
        self.deliver();
    }

    /// Hands over what is waiting, when the client listens.
    fn deliver(&self) {
        let mut state = lock(&self.state);
        if !state.listens || (state.out.is_empty() && !state.closed) {
            return;
        }
        state.listens = false;
        let out = std::mem::take(&mut state.out);
        drop(state);
        (self.hear)(if out.is_empty() {
            Heard::Closed
        } else {
            Heard::Bytes(out)
        });
    }
}

impl FakeDial {
    /// Puts a message in the inbox and tells whoever waits for it.
    pub fn arrive(&self, mail: FakeMail) {
        let mut server = lock(&self.0);
        server.mail.push(mail);
        let count = server.mail.len();
        let lines = server.lines.clone();
        drop(server);
        for line in lines {
            if lock(&line.state).idles.is_some() {
                line.say(&format!("* {count} EXISTS\r\n"));
            }
        }
    }

    /// Fails every connection from now on, or stops doing that.
    pub fn fail(&self, failure: Option<Failure>) {
        lock(&self.0).fails = failure;
    }

    /// Hangs up on everyone.
    pub fn hang_up(&self) {
        let lines = std::mem::take(&mut lock(&self.0).lines);
        for line in lines {
            lock(&line.state).closed = true;
            line.deliver();
        }
    }

    pub fn dialled(&self) -> Vec<String> {
        lock(&self.0).dialled.clone()
    }

    pub fn commands(&self) -> Vec<String> {
        lock(&self.0).commands.clone()
    }

    /// Whether this message was marked as read.
    pub fn is_seen(&self, uid: u32) -> bool {
        let server = lock(&self.0);
        server.mail.iter().any(|mail| mail.uid == uid && mail.seen)
    }

    /// How many connections are open.
    pub fn open(&self) -> usize {
        lock(&self.0).lines.len()
    }
}

impl Dial for FakeDial {
    fn dial(&self, host: &str, hear: Hear) -> Result<Box<dyn Wire>, Failure> {
        let mut server = lock(&self.0);
        server.dialled.push(host.to_owned());
        if let Some(failure) = server.fails {
            return Err(failure);
        }
        let state = State {
            out: b"* OK ready\r\n".to_vec(),
            ..State::default()
        };
        let line = Arc::new(Line {
            hear,
            state: Mutex::new(state),
        });
        server.lines.push(Arc::clone(&line));
        Ok(Box::new(FakeWire {
            server: self.clone(),
            line,
        }))
    }
}

struct FakeWire {
    server: FakeDial,
    line: Arc<Line>,
}

impl Wire for FakeWire {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        for line in String::from_utf8_lossy(bytes).lines() {
            let answer = self.answer(line);
            self.line.say(&answer);
        }
        Ok(())
    }

    fn listen(&mut self) -> Result<(), Failure> {
        lock(&self.line.state).listens = true;
        self.line.deliver();
        Ok(())
    }
}

impl Drop for FakeWire {
    fn drop(&mut self) {
        let mut server = lock(&self.server.0);
        server.lines.retain(|line| !Arc::ptr_eq(line, &self.line));
    }
}

impl FakeWire {
    fn answer(&self, line: &str) -> String {
        if line == "DONE" {
            let tag = lock(&self.line.state).idles.take();
            return tag.map_or(String::new(), |tag| format!("{tag} OK\r\n"));
        }
        let (tag, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut server = lock(&self.server.0);
        let mut words = rest.split(' ');
        let name = match words.next() {
            Some("UID") => format!("UID {}", words.next().unwrap_or_default()),
            name => name.unwrap_or_default().to_owned(),
        };
        server.commands.push(name.clone());
        let uid = words.next().and_then(|word| word.parse::<u32>().ok());
        let data = match name.as_str() {
            "CAPABILITY" => "* CAPABILITY IMAP4rev1 IDLE\r\n".to_owned(),
            "LOGIN" if !rest.ends_with(&format!("\"{}\"", server.password)) => {
                return format!("{tag} NO [AUTHENTICATIONFAILED] no\r\n");
            }
            "SELECT" => format!("* {} EXISTS\r\n", server.mail.len()),
            "FETCH" => {
                let numbered = server.mail.iter().enumerate();
                numbered.map(|(at, mail)| listed(at + 1, mail)).collect()
            }
            "UID FETCH" => {
                let mail = server.mail.iter().find(|mail| Some(mail.uid) == uid);
                mail.map_or(String::new(), |mail| {
                    let (uid, length) = (mail.uid, mail.text.len());
                    format!(
                        "* 1 FETCH (UID {uid} BODY[]<0> {{{length}}}\r\n{})\r\n",
                        mail.text
                    )
                })
            }
            "UID STORE" => {
                let mail = server.mail.iter_mut().find(|mail| Some(mail.uid) == uid);
                if let Some(mail) = mail {
                    mail.seen = true;
                }
                String::new()
            }
            "IDLE" => {
                lock(&self.line.state).idles = Some(tag.to_owned());
                return "+ idling\r\n".to_owned();
            }
            _ => String::new(),
        };
        format!("{data}{tag} OK\r\n")
    }
}

/// A message as the list gives it. The sender and the subject have to be
/// plain letters or encoded already.
fn listed(number: usize, mail: &FakeMail) -> String {
    let flags = if mail.seen { "\\Seen" } else { "" };
    let (uid, from) = (mail.uid, &mail.from);
    format!(
        "* {number} FETCH (UID {uid} FLAGS ({flags}) INTERNALDATE \"{}\" ENVELOPE (NIL \"{}\" \
         ((\"{from}\" NIL \"{}\" \"example.com\")) NIL NIL NIL NIL NIL NIL \"<{uid}@example.com>\"))\r\n",
        mail.received,
        mail.subject,
        from.to_lowercase().replace(' ', "."),
    )
}
