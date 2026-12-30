//! What the window calls: the one way in to everything here.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{
    IRawElementProviderSimple, UiaClientsAreListening, UiaDisconnectProvider,
    UiaReturnRawElementProvider, UiaRootObjectId,
};
use windows::core::Result;

use super::announce::Speaker;
use super::events;
use super::root::Root;
use super::shared::Shared;
use crate::accessibility::{Feed, Request, Tree};
use crate::platform::com::{Apartment, Threading};
use crate::platform::window::WindowId;

/// Stands between one window and UI Automation, on the thread of that
/// window.
///
/// While no program listens it does nothing: no tree is built, and nothing
/// is kept of what was on the panel. The window hands over how to build
/// the tree, not the tree.
///
/// Windows can bring the window a message in the middle of any call that
/// is made here, also one that ends up here again. All methods allow that.
///
/// It has to go before its thread ends, so it cannot be left in a
/// `thread_local`: what is in there goes while Windows is taking the
/// thread down, and COM then holds that up for seconds.
pub struct Host {
    shared: Arc<Shared>,
    feed: RefCell<Feed>,
    speaker: Speaker,
    /// Frames went by without being told: what is known of the panel is
    /// not what it shows.
    behind: Cell<bool>,
    /// COM has to be there for as long as objects are handed out.
    _apartment: Apartment,
}

impl Host {
    /// Makes the window known to UI Automation as soon as someone asks.
    ///
    /// `wake` is called, on any thread, when [`Host::requests`] has
    /// something to carry out or there is something to say. It has to
    /// return at once: post a message to the window. On that message the
    /// window carries out the requests and calls [`Host::drawn`].
    pub fn attach(window: WindowId, wake: impl Fn() + Send + Sync + 'static) -> Result<Self> {
        let speaker = Speaker::find();
        Ok(Self {
            _apartment: Apartment::enter(Threading::Single)?,
            shared: Shared::new(window, Box::new(wake)),
            feed: RefCell::new(Feed::new(speaker.voice())),
            speaker,
            behind: Cell::new(true),
        })
    }

    /// Whether a program listens for events, or holds on to an element of
    /// the panel that it got earlier.
    pub fn is_heard(&self) -> bool {
        // SAFETY: the call takes nothing and only reads a flag.
        let listening = unsafe { UiaClientsAreListening() }.as_bool();
        listening || Arc::strong_count(&self.shared) > 1
    }

    /// Tells what changed, after a frame was drawn or the panel was shown
    /// or hidden. `build` makes the tree of what is on the panel now; it
    /// is only called when someone listens.
    pub fn drawn(&self, build: impl FnOnce() -> Tree) {
        if !self.is_heard() {
            if !self.behind.replace(true) {
                self.feed.borrow_mut().forget();
                self.shared.set_tree(self.feed.borrow().tree());
            }
            return;
        }
        self.behind.set(false);
        let tree = build();
        let (tree, changes) = {
            let mut feed = self.feed.borrow_mut();
            let changes = feed.advance(tree);
            (feed.tree(), changes)
        };
        self.shared.set_tree(Arc::clone(&tree));
        for change in &changes {
            // Nobody can do anything about a listener that went away in
            // the meantime, and the next one gets the whole tree.
            let _ = events::tell(&self.shared, &tree, change, self.speaker);
        }
    }

    /// Has `words` said by whoever listens, such as "Gekopieerd". They go
    /// out with the next frame, and wake the window for when there is no
    /// reason to draw one.
    pub fn announce(&self, words: &str) {
        if self.is_heard() {
            self.feed.borrow_mut().announce(words);
            self.shared.wake();
        }
    }

    /// Answers `WM_GETOBJECT`. `None` leaves the message to Windows: it
    /// asks for something older than UI Automation, or the host is
    /// detached.
    pub fn answer(
        &self,
        wparam: usize,
        lparam: isize,
        build: impl FnOnce() -> Tree,
    ) -> Option<isize> {
        // Only the lower half counts: some senders leave the upper half
        // of the parameter at zero, others extend the sign into it.
        if lparam as i32 != UiaRootObjectId || self.shared.tree().is_err() {
            return None;
        }
        if self.behind.replace(false) {
            // The one who asks is about to read everything, so there is
            // nothing to tell yet.
            let tree = build();
            self.feed.borrow_mut().adopt(tree);
            self.shared.set_tree(self.feed.borrow().tree());
        }
        let root = IRawElementProviderSimple::from(Root::new(&self.shared));
        // SAFETY: the parameters are those of the message, which came to
        // this window, and the object is alive. Windows takes references
        // of its own.
        let result = unsafe {
            UiaReturnRawElementProvider(
                self.shared.window.hwnd(),
                WPARAM(wparam),
                LPARAM(lparam),
                &root,
            )
        };
        Some(result.0)
    }

    /// What was asked since the last time, in that order.
    pub fn requests(&self) -> Vec<Request> {
        self.shared.take_requests()
    }

    /// Lets go of everything UI Automation holds, when the window is being
    /// destroyed. Objects that programs still have only say from now on
    /// that their element is gone. Runs by itself when the host goes.
    pub fn detach(&self) {
        if self.shared.tree().is_err() {
            return;
        }
        let root = IRawElementProviderSimple::from(Root::new(&self.shared));
        // This comes first: to find what belongs to the panel, UI
        // Automation asks the panel which window it is.
        // SAFETY: the object is alive for the whole call. After a failure
        // the objects are still there, and say that they stand for nothing.
        let _ = unsafe { UiaDisconnectProvider(&root) };
        self.shared.close();
        self.feed.borrow_mut().forget();
        // SAFETY: with no object and zero for both parameters the call
        // tells UI Automation that this window has nothing for it any more.
        // It checks the window itself.
        unsafe {
            UiaReturnRawElementProvider(
                self.shared.window.hwnd(),
                WPARAM(0),
                LPARAM(0),
                None::<&IRawElementProviderSimple>,
            )
        };
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.detach();
    }
}
