//! The app behind the clipboard page: it keeps the history, pastes from it
//! and lends the page what it shows.
//!
//! What the run loop does with it, all on the thread of the window:
//!
//! - [`ClipboardApp::allow`] follows the settings: nothing is looked at
//!   while the page is off or the user does not want copies remembered.
//! - It makes one with [`ClipboardApp::start`] on the service window. The
//!   `wake` it gives is called on this thread and on others; it posts a
//!   message to the window, and on that message the loop calls
//!   [`ClipboardApp::take_in`] and draws when that returns true. Without
//!   this object nothing of the clipboard is ever looked at.
//! - It calls [`ClipboardApp::opening`] before the panel takes the
//!   keyboard: that is when the window to paste into is still in front.
//! - It lends [`ClipboardApp::lend`]`.model()` as `Models::clipboard`, and
//!   lets go of it before it handles the next message.
//! - After every frame and all input it passes the wants of the host to
//!   [`ClipboardApp::set_wants`]; a panel that hides passes `Wants::NONE`.
//! - `Effect::Clipboard` goes to [`ClipboardApp::carry_out`]. When that
//!   returns [`After::Paste`] the loop closes the panel, gives the keyboard
//!   back, and once the key or button that asked is up calls
//!   [`ClipboardApp::paste_now`]. When that returns false it opens the
//!   panel on the clipboard again, which says why.
//! - `Effect::CopyText`, from any page, goes to
//!   [`ClipboardApp::copy_text`].
//! - For `Effect::CarryText` it borrows nothing and calls
//!   `Carry::carry_text` with the port, as for `Effect::Carry`, and passes
//!   the end of the drag to [`ClipboardApp::dragged_out`].
//! - `Effect::PasteText` types what [`ClipboardApp::text_to_paste`] gives.

mod pictures;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use std::cell::{Cell, Ref};
use std::rc::Rc;

pub use super::tray::Wake;
use crate::clipboard::history::Limits;
use crate::clipboard::item::{Image, ItemId};
use crate::clipboard::listener::LiveHistory;
use crate::clipboard::paste::PasteMode;
use crate::clipboard::port::{Form, PasteError, PasteTarget, Port, ReadError};
use crate::clipboard::watch::{Outcome, Watch};
use crate::pages::clipboard::Pictures as Shows;
use crate::pages::effect::Copied;
use crate::pages::{ClipEffect, ClipModel, Want, Wants};
use crate::platform::service_window::ServiceWindow;
use crate::platform::thumbnails::Found;
use crate::shelf::carry::DragEnd;
use crate::strings::{Lang, Text};
use pictures::Pictures;

/// What the clipboard needs of the rest of the app and of Windows.
pub struct Parts {
    pub port: Box<dyn Port>,
    pub lang: Lang,
    pub wake: Wake,
    /// The clipboard page is switched on.
    pub page_on: bool,
    /// The user wants what is copied remembered.
    pub keep: bool,
}

/// An item the user asked for, until the keys are up.
#[derive(Clone, Copy)]
struct Pending {
    id: ItemId,
    mode: PasteMode,
}

pub struct ClipboardApp {
    history: LiveHistory,
    pictures: Pictures,
    lang: Lang,
    /// The last change the history had something to say about, until it is
    /// taken in.
    heard: Rc<Cell<Option<Outcome>>>,
    page_on: bool,
    /// Off is what the page calls paused.
    keep: bool,
    problem: Option<String>,
    /// The window the user came from.
    target: Option<PasteTarget>,
    pending: Option<Pending>,
}

/// What is left for the rest of the app after a wish of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    /// The item is on the clipboard now, and nothing is going to paste it.
    Copied,
    /// The panel has to close so that [`ClipboardApp::paste_now`] can paste.
    Paste,
}

/// The history, lent for one frame or one input.
pub struct Lent<'a> {
    watch: Ref<'a, Watch>,
    app: &'a ClipboardApp,
}

impl ClipboardApp {
    /// Starts keeping what is copied from now on, when `parts` allows it.
    pub fn start(window: &ServiceWindow, parts: Parts) -> Self {
        let heard = Rc::new(Cell::new(None));
        let told = Rc::clone(&heard);
        let wake = Wake::clone(&parts.wake);
        let history = LiveHistory::attach(window, parts.port, Limits::default(), move |outcome| {
            if matches!(outcome, Outcome::Recorded { .. } | Outcome::Failed(_)) {
                told.set(Some(outcome));
                wake();
            }
        });
        let mut app = Self {
            history,
            pictures: Pictures::new(parts.wake),
            lang: parts.lang,
            heard,
            page_on: parts.page_on,
            keep: parts.keep,
            problem: None,
            target: None,
            pending: None,
        };
        app.follow();
        app
    }

    /// What the settings allow now. A page that is switched off forgets
    /// what was kept, so that switching it on starts afresh.
    pub fn allow(&mut self, page_on: bool, keep: bool) {
        if (page_on, keep) == (self.page_on, self.keep) {
            return;
        }
        let closed = self.page_on && !page_on;
        self.page_on = page_on;
        self.keep = keep;
        self.problem = None;
        self.follow();
        if closed {
            self.forget();
        }
    }

    /// Listens to Windows, or lets go of it. What is copied while nobody
    /// listens is never looked at.
    fn follow(&mut self) {
        if self.page_on && self.keep {
            self.listen();
        } else if let Err(error) = self.history.stop_listening() {
            self.problem = Some(self.sentence(error));
        }
    }

    /// Drops everything that was kept, pinned items too.
    fn forget(&mut self) {
        self.change(Watch::forget_all);
        self.heard.set(None);
        self.pending = None;
        self.target = None;
    }

    /// Sentences from now on are in `lang`.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    fn listen(&mut self) {
        if let Err(error) = self.history.listen() {
            self.problem = Some(self.sentence(error));
        }
    }

    fn sentence(&self, error: ReadError) -> String {
        let text = match error {
            ReadError::Busy => Text::ClipBusy,
            _ => Text::ClipFailed,
        };
        text.get(self.lang).to_owned()
    }

    /// Returns whether there is something new to draw.
    pub fn take_in(&mut self) -> bool {
        let pictures = self.pictures.take_in();
        match self.heard.take() {
            Some(Outcome::Failed(error)) => {
                self.problem = Some(self.sentence(error));
                true
            }
            Some(_) => {
                self.problem = None;
                true
            }
            None => pictures,
        }
    }

    /// The panel is about to take the keyboard.
    pub fn opening(&mut self) {
        self.target = self.history.focused();
        self.pending = None;
        self.problem = None;
    }

    /// `None` while a change of the clipboard is being looked at.
    pub fn lend(&self) -> Option<Lent<'_>> {
        let watch = self.history.borrow()?;
        Some(Lent { watch, app: self })
    }

    pub fn set_wants(&mut self, wants: Wants) {
        if !wants.has(Want::Clippings) {
            self.pictures.clear();
        }
    }

    /// How many items the user pinned.
    pub fn pinned(&self) -> usize {
        let pinned = |watch: &Watch| {
            let items = watch.history().items().iter();
            items.filter(|item| item.is_pinned()).count()
        };
        self.history.view(pinned).unwrap_or(0)
    }

    /// Does what the page asked.
    pub fn carry_out(&mut self, effect: ClipEffect) -> After {
        self.problem = None;
        match effect {
            ClipEffect::Paste { id, plain } => {
                let mode = PasteMode::from_shift(plain);
                if self.target.is_some() {
                    self.pending = Some(Pending { id, mode });
                    return After::Paste;
                }
                // With nowhere to paste, the item is still wanted.
                let copied = self.history.copy(id, mode);
                let done = copied.is_ok();
                self.report(copied.and(Err(PasteError::NotPasted)));
                if done {
                    return After::Copied;
                }
            }
            ClipEffect::Pin { id, pinned } => self.change(|watch| {
                watch.set_pinned(id, pinned);
            }),
            ClipEffect::Delete(id) => self.change(|watch| {
                watch.delete(id);
            }),
            ClipEffect::ClearAll => self.change(Watch::clear),
            ClipEffect::ForgetAll => self.forget(),
            // The part keeps the choice in the settings as well.
            ClipEffect::Pause(paused) => self.allow(self.page_on, !paused),
        }
        After::Nothing
    }

    fn change(&mut self, change: impl FnOnce(&mut Watch)) {
        if self.history.edit(change).is_none() {
            self.problem = Some(self.sentence(ReadError::Busy));
        }
        // What was removed must not stay behind as a picture.
        self.pictures.clear();
    }

    /// Pastes what was asked for into the window the user came from. False
    /// means it did not get there; the page says why, and what could be
    /// put on the clipboard is still on it.
    pub fn paste_now(&mut self) -> bool {
        let Some(pending) = self.pending.take() else {
            return true;
        };
        let pasted = match self.target {
            Some(target) => self.history.paste(pending.id, pending.mode, target),
            None => Err(PasteError::NotPasted),
        };
        let done = pasted.is_ok();
        self.report(pasted);
        done
    }

    /// Puts a text on the clipboard: an answer to a sum, or what another
    /// page offers to copy. Returns whether it got there.
    pub fn copy_text(&mut self, text: &Copied) -> bool {
        let form = if text.is_secret() {
            Form::Secret(text.as_str())
        } else {
            Form::Text(text.as_str())
        };
        let written = self.history.write_text(form);
        let done = written.is_ok();
        self.report(written);
        done
    }

    /// The text on the clipboard, for a field of the panel. What is marked
    /// as private is not handed out: a field may be one that is saved.
    pub fn text_to_paste(&mut self) -> Option<String> {
        match self.history.read_text() {
            Ok(text) => text,
            Err(error) => {
                self.problem = Some(self.sentence(error));
                None
            }
        }
    }

    /// A drag of a text out of the panel ended.
    pub fn dragged_out(&mut self, end: DragEnd) {
        self.problem = end.sentence().map(|text| text.get(self.lang).to_owned());
    }

    fn report(&mut self, result: Result<(), PasteError>) {
        self.problem = result.err().map(|error| error.sentence(self.lang));
    }
}

impl Lent<'_> {
    pub fn model(&self) -> ClipModel<'_> {
        ClipModel {
            history: self.watch.history(),
            paused: !self.app.keep,
            problem: self.app.problem.as_deref(),
            pictures: self,
        }
    }
}

impl Shows for Lent<'_> {
    fn find(&self, image: &Image, longest: u32) -> Found {
        let handle = image.pixels;
        let file = || self.watch.pictures().get(handle);
        self.app.pictures.find(handle, longest, file)
    }
}
