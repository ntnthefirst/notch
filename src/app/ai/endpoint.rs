//! The address that AI tools can talk to: there when the user switched it
//! on or linked a tool to it, and not otherwise.

use crate::ai::connection::{Connection, Mode};
use crate::ai::link::Address;
use crate::mcp::http::{self, Gate, Key, Server};
use crate::pages::ai::Connected;
use crate::storage::DataDir;
use crate::strings::Text;

pub(super) struct Endpoint {
    gate: Gate,
    dir: DataDir,
    saved: Connection,
    server: Option<Server>,
    /// The address of the server.
    url: String,
}

impl Endpoint {
    /// Listens again when it did so the last time.
    pub(super) fn start(gate: Gate, dir: DataDir) -> Self {
        let mut endpoint = Self {
            gate,
            saved: Connection::load(&dir),
            dir,
            server: None,
            url: String::new(),
        };
        if endpoint.saved.mode != Mode::Off {
            endpoint.open();
        }
        endpoint
    }

    /// Where tools connect now, with which key.
    pub(super) fn address(&self) -> Option<Address<'_>> {
        self.server.as_ref()?;
        Some(Address {
            url: &self.url,
            key: self.saved.key.as_ref()?,
        })
    }

    pub(super) fn view(&self) -> Connected {
        Connected {
            on: self.saved.mode != Mode::Off,
            url: self.address().map(|address| address.url.to_owned()),
        }
    }

    pub(super) fn key(&self) -> Option<Key> {
        self.address().map(|address| address.key.clone())
    }

    /// The user's own switch. `linked` says that a tool has an address. Off
    /// is off for linked tools too; the key stays, so they work again when
    /// it goes on.
    pub(super) fn switch(&mut self, on: bool, linked: bool) -> Option<Text> {
        if !on {
            self.server = None;
            self.saved.mode = Mode::Off;
            return self.save();
        }
        if !self.open() {
            return Some(Text::AiNoPort);
        }
        self.saved.mode = Mode::Always;
        if !linked {
            self.keep_port();
        }
        self.save()
    }

    /// Makes sure a tool can be linked to the address, now and after the
    /// next start.
    pub(super) fn for_link(&mut self) -> Result<Address<'_>, Text> {
        if !self.open() {
            return Err(Text::AiNoPort);
        }
        if self.saved.mode == Mode::Off {
            self.saved.mode = Mode::ForLinks;
        }
        self.keep_port();
        match self.save() {
            Some(problem) => Err(problem),
            None => self.address().ok_or(Text::AiNoPort),
        }
    }

    /// Without a tool that uses it, an address that was only there for the
    /// links goes, and its key with it.
    pub(super) fn tidy(&mut self, linked: bool) {
        if linked || self.saved.mode != Mode::ForLinks {
            return;
        }
        self.server = None;
        self.saved.mode = Mode::Off;
        self.saved.key = None;
        // Nothing was lost when this fails: the next start listens once
        // more, with a key nobody has.
        let _ = self.save();
    }

    /// Takes a new key. The old one stays in use when the new one cannot be
    /// saved.
    pub(super) fn change_key(&mut self) -> Text {
        let Ok(new) = Key::random() else {
            return Text::AiLinkNotSaved;
        };
        let old = self.saved.key.replace(new.clone());
        if let Some(problem) = self.save() {
            self.saved.key = old;
            return problem;
        }
        if let Some(server) = &self.server {
            server.change_key(new);
        }
        Text::AiNewKey
    }

    /// Listens, when it does not do so yet.
    fn open(&mut self) -> bool {
        if self.server.is_some() {
            return true;
        }
        let key = match &self.saved.key {
            Some(key) => key.clone(),
            None => match Key::random() {
                Ok(key) => key,
                Err(_) => return false,
            },
        };
        let wanted = self.saved.port.unwrap_or(self.gate.first_port);
        let server = http::listen(wanted)
            .and_then(|listener| Server::start(listener, key.clone(), self.gate.panel.clone()));
        let Ok(server) = server else {
            return false;
        };
        self.url = http::address(server.port());
        self.server = Some(server);
        self.saved.key = Some(key);
        true
    }

    /// Remembers the port. Left alone while linked tools know another one:
    /// the program that is on it now may be gone at the next start.
    fn keep_port(&mut self) {
        self.saved.port = self.server.as_ref().map(Server::port);
    }

    fn save(&self) -> Option<Text> {
        let saved = self.saved.save(&self.dir);
        saved.err().map(|_| Text::AiLinkNotSaved)
    }
}
