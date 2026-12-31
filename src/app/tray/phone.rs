//! Sharing with a phone, for as long as the page shows its code.

use std::path::PathBuf;

use super::News;
use super::worker::{Post, Worker};
use crate::pages::tray::model::{Link, Offered, Received, Sharing as Lent, name_of};
use crate::phone::server::{Config, Offered as Offer, Server};
use crate::phone::session::{Event, Limits, StopReason};
use crate::phone::sharing::Sharing;
use crate::phone::token::Token;
use crate::platform::random;
use crate::qr::{self, Level, Matrix};
use crate::shelf::disk;
use crate::strings::{Lang, Text};

enum State {
    Starting,
    Open(Matrix),
    Ended,
    Failed(Text),
}

/// The files for the phone, after a look at the disk.
pub struct Offers {
    ticket: u64,
    files: Vec<Offer>,
    /// There were folders among them. A phone downloads files.
    pub(super) had_folders: bool,
}

pub(super) struct Phone {
    port: Box<dyn Sharing>,
    /// Where files from the phone go. `None` when Windows does not say.
    folder: Option<PathBuf>,
    lang: Lang,
    state: State,
    server: Option<Server>,
    /// Counts the sessions, so that what an old one says is recognised.
    session: u64,
    looks: u64,
    /// `None` while the disk is being asked about them.
    offers: Option<Vec<Offer>>,
    offered: Vec<Offered>,
    received: Vec<Received>,
}

impl Phone {
    pub(super) fn new(port: Box<dyn Sharing>, folder: Option<PathBuf>, lang: Lang) -> Self {
        Self {
            port,
            folder,
            lang,
            state: State::Starting,
            server: None,
            session: 0,
            looks: 0,
            offers: Some(Vec::new()),
            offered: Vec::new(),
            received: Vec::new(),
        }
    }

    /// The language of the sessions that start from now on.
    pub(super) const fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    #[cfg(all(test, feature = "dev"))]
    pub(super) const fn server(&self) -> Option<&Server> {
        self.server.as_ref()
    }

    #[cfg(all(test, feature = "dev"))]
    pub(super) const fn session(&self) -> u64 {
        self.session
    }

    /// These are the files the phone can download.
    pub(super) fn look(&mut self, files: Vec<PathBuf>, worker: &Worker, post: &Post) {
        self.looks += 1;
        self.offers = None;
        if self.server.is_none() {
            self.state = State::Starting;
        }
        let (ticket, post) = (self.looks, post.clone());
        worker.run(move || {
            let mut had_folders = false;
            let mut offers = Vec::new();
            for path in files {
                match disk::look(&path) {
                    Some(facts) if facts.folder => had_folders = true,
                    Some(_) => offers.push(Offer {
                        name: name_of(&path),
                        path,
                    }),
                    None => {}
                }
            }
            post.send(News::Offers(Offers {
                ticket,
                files: offers,
                had_folders,
            }));
        });
    }

    /// Returns whether the files are the ones that are waited for.
    pub(super) fn offers(&mut self, offers: Offers) -> bool {
        if offers.ticket != self.looks {
            return false;
        }
        let lent = offers.files.iter().map(|file| Offered {
            name: file.name.clone(),
            fetched: false,
        });
        self.offered = lent.collect();
        if let Some(server) = &self.server {
            server.offer(offers.files.clone());
        }
        self.offers = Some(offers.files);
        true
    }

    /// Opens the door, once it is known what is behind it.
    pub(super) fn start(&mut self, post: &Post) {
        let Some(offers) = &self.offers else {
            return;
        };
        if self.server.is_some() || !matches!(self.state, State::Starting) {
            return;
        }
        self.session += 1;
        self.state = match self.open(offers.clone(), post.clone()) {
            Ok((server, code)) => {
                self.server = Some(server);
                State::Open(code)
            }
            Err(reason) => State::Failed(reason),
        };
    }

    fn open(&self, offers: Vec<Offer>, post: Post) -> Result<(Server, Matrix), Text> {
        let folder = self.folder.clone().ok_or(Text::PhoneFolderFailed)?;
        let mut secret = [0; 16];
        // A door with a guessable key stays shut.
        random::fill(&mut secret).map_err(|_| Text::PhoneStartFailed)?;
        let config = Config {
            token: Token::from_random(secret),
            receive_folder: folder,
            language: self.lang,
            limits: Limits::default(),
            page_active: true,
        };
        let session = self.session;
        let tell = Box::new(move |event| post.send(News::Phone(session, event)));
        let server = self.port.start(config, offers, tell);
        let server = server.map_err(|error| error.text())?;
        // The least correction gives the largest modules, and a screen
        // has no scratches to correct for.
        let code = qr::encode(server.link().as_bytes(), Level::L);
        let code = code.map_err(|_| Text::PhoneStartFailed)?;
        Ok((server, code))
    }

    /// Something happened in the session with this number. Returns
    /// whether it is news.
    pub(super) fn event(&mut self, session: u64, event: Event, worker: &Worker) -> bool {
        if session != self.session {
            return false;
        }
        match event {
            Event::FileReceived { name, bytes } => {
                let Some(folder) = &self.folder else {
                    return false;
                };
                let path = folder.join(name);
                self.received.insert(0, Received { path, bytes });
            }
            Event::FileDownloaded { index } => {
                let Some(file) = self.offered.get_mut(index) else {
                    return false;
                };
                file.fetched = true;
            }
            Event::Stopped(StopReason::PageClosed) => return false,
            Event::Stopped(_) => {
                self.close(worker);
                self.state = State::Ended;
            }
        }
        true
    }

    /// Lets the next look at the page share again.
    pub(super) fn again(&mut self) {
        self.state = State::Starting;
    }

    /// The page is gone: shuts the door and forgets the session. Returns
    /// the files that came in.
    pub(super) fn stop(&mut self, worker: &Worker) -> Vec<PathBuf> {
        self.close(worker);
        self.session += 1;
        self.looks += 1;
        self.state = State::Starting;
        self.offers = Some(Vec::new());
        self.offered.clear();
        let received = std::mem::take(&mut self.received).into_iter();
        received.map(|file| file.path).collect()
    }

    fn close(&mut self, worker: &Worker) {
        if let Some(server) = self.server.take() {
            // The door shuts now. Waiting for its threads takes a moment.
            server.page_closed();
            worker.run(move || drop(server));
        }
    }

    pub(super) fn lend(&self) -> Lent<'_> {
        Lent {
            stage: match &self.state {
                State::Starting => Link::Starting,
                State::Open(code) => Link::Open(code),
                State::Ended => Link::Ended,
                State::Failed(reason) => Link::Failed(*reason),
            },
            offered: &self.offered,
            received: &self.received,
        }
    }
}
