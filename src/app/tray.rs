//! The app behind the tray page: it keeps the files, converts them and
//! shares them with a phone, and lends the page what it shows.
//!
//! What the run loop does with it, all on the thread of the window:
//!
//! - It makes one with [`TrayApp::start`]. The `wake` it gives is called
//!   on other threads; it posts a message to the window, and on that
//!   message the loop calls [`TrayApp::take_in`] and draws when that
//!   returns true.
//! - It lends [`TrayApp::model`] as `Models::tray` in every context.
//! - After every frame and all input it passes the wants of the host to
//!   [`TrayApp::set_wants`]. That starts and stops the pictures and the
//!   sharing with a phone, so a panel that hides has to pass
//!   `Wants::NONE`.
//! - `Effect::Tray` goes to [`TrayApp::carry_out`]. `Effect::Take`, and
//!   what the menu of Explorer hands over, goes to [`TrayApp::take`]; it
//!   returns whether the panel has to open on the tray. Text for a note is
//!   not for the tray: `Action::Note` goes to the notes.
//! - For `Effect::Carry` it borrows nothing, calls [`carry`] with the port
//!   and passes the end of the drag to [`TrayApp::dragged_out`].

mod album;
mod conversion;
mod keeping;
mod phone;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
mod worker;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;

use crate::children::Children;
use crate::convert::plan::{Abilities, Target};
use crate::opener::Opener;
use crate::pages::drops::Carried;
use crate::pages::tray::model::View;
use crate::pages::{TrayEffect, TrayModel, Want, Wants};
use crate::phone::session::Event;
use crate::phone::sharing::Sharing;
use crate::shelf::carry::{Carry, DragEnd, Held};
use crate::shelf::model::Shelf;
use crate::shelf::targets::Action;
use crate::shelf::{disk, store};
use crate::smart::counters::{Counters, Usage, Used};
use crate::storage::{DataDir, Note};
use crate::strings::{Lang, Text};
use album::Album;
pub use album::MakeThumbnails;
use conversion::{Choices, Converting};
use keeping::Looked;
use phone::{Offers, Phone};
pub use worker::Wake;
use worker::{Post, Worker};

/// The formats the user picks are counted for this app: files in the tray
/// come from there, and which other program they passed through is not
/// known.
const FILES_COME_FROM: &str = "explorer.exe";

/// What the tray needs of the rest of the app and of Windows.
pub struct Parts {
    pub data: DataDir,
    pub lang: Lang,
    pub opener: Arc<dyn Opener>,
    pub children: Arc<dyn Children>,
    pub sharing: Box<dyn Sharing>,
    /// Where files from a phone go: `platform::folders::downloads`.
    pub downloads: Option<PathBuf>,
    /// `Thumbnails::start`.
    pub thumbnails: MakeThumbnails,
    /// `convert::abilities`.
    pub abilities: fn() -> Abilities,
    /// What the app learned, shared with whoever saves it.
    pub counters: Rc<RefCell<Counters>>,
}

/// The time, on both clocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    /// On the clock of the app, as in `Context::now_ms`.
    pub ms: u64,
    /// Since the Unix epoch.
    pub unix_ms: u64,
}

/// What other threads have to tell.
enum News {
    /// The list was read, or why it is empty.
    Loaded(Shelf, Option<Note>),
    Keep(Looked),
    Refreshed(Looked),
    NotSaved,
    NotOpened(String),
    Choices(Choices),
    Offers(Offers),
    /// From the session with this number.
    Phone(u64, Event),
}

pub struct TrayApp {
    data: DataDir,
    lang: Lang,
    opener: Arc<dyn Opener>,
    children: Arc<dyn Children>,
    abilities: fn() -> Abilities,
    counters: Rc<RefCell<Counters>>,
    view: View,
    /// `None` while the list is being read.
    shelf: Option<Shelf>,
    /// There is a list on the disk that could not be read. It is left
    /// alone: the next start may be able to.
    is_unread: bool,
    problem: Option<String>,
    converting: Converting,
    phone: Phone,
    album: Album,
    wants: Wants,
    news: Receiver<News>,
    post: Post,
    // Last: it finishes what the others left it on the way out.
    worker: Worker,
}

impl TrayApp {
    /// Starts reading the list of files.
    pub fn start(parts: Parts, wake: Wake) -> Self {
        let (post, news) = Post::new(wake);
        let worker = Worker::start();
        let app = Self {
            data: parts.data,
            lang: parts.lang,
            opener: parts.opener,
            children: parts.children,
            abilities: parts.abilities,
            counters: parts.counters,
            view: View::Shelf,
            shelf: None,
            is_unread: false,
            problem: None,
            converting: Converting::new(),
            phone: Phone::new(parts.sharing, parts.downloads, parts.lang),
            album: Album::new(parts.thumbnails, post.wake()),
            wants: Wants::NONE,
            news,
            post,
            worker,
        };
        let (data, post) = (app.data.clone(), app.post.clone());
        app.worker.run(move || {
            let loaded = store::load(&data);
            let shelf = Shelf::restore(loaded.value.entries, disk::look);
            post.send(News::Loaded(shelf, loaded.note));
        });
        app
    }

    /// What the page shows, or `None` while the list is being read.
    pub fn model(&self) -> Option<TrayModel<'_>> {
        Some(TrayModel {
            view: self.view,
            shelf: self.shelf.as_ref()?,
            problem: self.problem.as_deref(),
            conversion: self.converting.lend(),
            sharing: self.phone.lend(),
            finished: self.converting.finished(),
            pictures: &self.album,
        })
    }

    /// What the page on screen wants now.
    pub fn set_wants(&mut self, wants: Wants, now: Moment) {
        let before = std::mem::replace(&mut self.wants, wants);
        let turned = |want| (wants.has(want), before.has(want));
        match turned(Want::Thumbnails) {
            (true, false) => {
                if self.converting.is_old(now) && self.view == View::Convert {
                    self.view = View::Shelf;
                }
                self.refresh();
            }
            (false, true) => self.album.clear(),
            _ => {}
        }
        match turned(Want::Sharing) {
            (true, false) => self.phone.start(&self.post),
            (false, true) => self.stop_sharing(),
            _ => {}
        }
        self.look_at_result();
    }

    /// A result on screen is seen.
    fn look_at_result(&mut self) {
        if self.wants.has(Want::Thumbnails) && self.view == View::Convert {
            self.converting.seen();
        }
    }

    /// Shows a view of the page.
    fn show(&mut self, view: View) {
        // What ended in the meantime comes before the files.
        let waits = self.converting.is_running() || self.converting.is_unseen();
        let leaves_phone = self.view == View::Phone && view == View::Shelf;
        self.view = if leaves_phone && waits {
            View::Convert
        } else {
            view
        };
        self.look_at_result();
    }

    /// The code is gone from the screen, so the door shuts. What came in
    /// is kept at hand.
    fn stop_sharing(&mut self) {
        let received = self.phone.stop(&self.worker);
        if !received.is_empty() {
            self.keep(received);
        }
        if self.view == View::Phone {
            self.show(View::Shelf);
        }
    }

    /// Does what the page asked.
    pub fn carry_out(&mut self, effect: TrayEffect, now: Moment) {
        self.problem = None;
        match effect {
            TrayEffect::Show(view) => self.show(view),
            TrayEffect::Pick(id, mods) => {
                if let Some(shelf) = &mut self.shelf {
                    shelf.click(id, mods);
                }
            }
            TrayEffect::PickAll => {
                if let Some(shelf) = &mut self.shelf {
                    shelf.select_all();
                }
            }
            TrayEffect::Remove(ids) => {
                let gone = self.shelf.as_mut().map(|shelf| shelf.remove(&ids));
                for item in gone.unwrap_or_default() {
                    self.album.forget(&item.path);
                }
                self.save();
            }
            TrayEffect::Open(path) => self.open(path),
            TrayEffect::Convert(target) => self.convert(target, now),
            TrayEffect::Cancel => self.converting.cancel(),
            TrayEffect::KeepMade => {
                self.keep(self.converting.made().to_vec());
                self.view = View::Shelf;
            }
            TrayEffect::ShareAgain => {
                self.phone.again();
                if self.wants.has(Want::Sharing) {
                    self.phone.start(&self.post);
                }
            }
        }
    }

    /// Takes files that were dropped or handed over. Returns whether the
    /// user has to go on on the page of the tray.
    pub fn take(&mut self, action: Action) -> bool {
        self.problem = None;
        match action {
            Action::Keep(files) => {
                self.keep(files);
                if self.view != View::Phone {
                    self.view = View::Shelf;
                }
                false
            }
            Action::Convert(_) if self.converting.is_running() => {
                // One at a time. The user sees which one, and that the
                // other files have to wait.
                self.view = View::Convert;
                self.problem = Some(Text::ConvertStillBusy.get(self.lang).to_owned());
                true
            }
            Action::Convert(files) => {
                self.view = View::Convert;
                let used = self.formats_used();
                self.converting
                    .look(files, used, self.abilities, &self.worker, &self.post);
                true
            }
            Action::SendToPhone(files) => {
                self.view = View::Phone;
                self.phone.look(files, &self.worker, &self.post);
                true
            }
            Action::Note(_) => false,
        }
    }

    /// A drag of files out of the panel ended.
    pub fn dragged_out(&mut self, end: DragEnd) {
        let sentence = end.sentence().map(|text| text.get(self.lang).to_owned());
        self.problem = sentence;
        // Whoever took the files may have moved them.
        self.refresh();
    }

    /// Takes in what other threads have done. Returns whether there is
    /// something new to draw.
    pub fn take_in(&mut self, now: Moment) -> bool {
        let mut fresh = self.album.take_in();
        while let Ok(news) = self.news.try_recv() {
            fresh |= self.hear(news, now);
        }
        let (moved, ended) = self.converting.take_in(now, &self.worker);
        if ended && self.view != View::Phone {
            self.view = View::Convert;
            self.look_at_result();
        }
        fresh | moved
    }

    fn hear(&mut self, news: News, now: Moment) -> bool {
        match news {
            News::Loaded(shelf, note) => {
                self.shelf = Some(shelf);
                self.is_unread = matches!(note, Some(Note::Unreadable(_)));
                let sentence = note.map(|note| store::note_sentence(&note, self.lang));
                self.problem = sentence.map(str::to_owned);
            }
            News::Keep(files) => self.kept(files, now),
            News::Refreshed(files) => return self.refreshed(&files),
            News::NotSaved => {
                self.problem = Some(store::save_failed_sentence(self.lang).to_owned());
            }
            News::NotOpened(sentence) => self.problem = Some(sentence),
            News::Choices(choices) => return self.converting.choices(choices),
            News::Offers(offers) => {
                let had_folders = offers.had_folders;
                if !self.phone.offers(offers) {
                    return false;
                }
                if had_folders {
                    self.problem = Some(Text::PhoneNoFolders.get(self.lang).to_owned());
                }
                if self.wants.has(Want::Sharing) {
                    self.phone.start(&self.post);
                }
            }
            News::Phone(session, event) => return self.phone.event(session, event, &self.worker),
        }
        true
    }

    /// Opens a file or folder. The program behind it can take its time, so
    /// this gets a thread of its own and nothing else waits for it.
    fn open(&mut self, path: PathBuf) {
        let (opener, lang, post) = (Arc::clone(&self.opener), self.lang, self.post.clone());
        let thread = thread::Builder::new().name("notch-open".to_owned());
        let started = thread.spawn(move || {
            if let Err(failure) = opener.file(&path) {
                post.send(News::NotOpened(failure.sentence(lang)));
            }
        });
        if started.is_err() {
            self.problem = Some(Text::FileOpenFailed.get(self.lang).to_owned());
        }
    }

    fn convert(&mut self, target: Target, now: Moment) {
        let started = self
            .converting
            .start(target, self.lang, &self.children, &self.post);
        if started {
            let mut counters = self.counters.borrow_mut();
            counters.record(Usage::Format, FILES_COME_FROM, target.key(), now.unix_ms);
        }
    }

    /// The formats the user picked before, most used first.
    fn formats_used(&self) -> Vec<Used> {
        let apps = self.counters.borrow().summary().into_iter();
        apps.flat_map(|app| app.formats).collect()
    }
}

/// Drags files out of the panel, with the middle of their picture under
/// the pointer. Returns when the user lets go. Windows runs the messages
/// of the window until then, so the caller holds on to nothing.
pub fn carry(port: &dyn Carry, carried: &Carried) -> DragEnd {
    let held = carried.picture.as_deref().map(|picture| Held {
        picture,
        hold: (picture.width() / 2, picture.height() / 2),
    });
    port.carry(&carried.files, held)
}
