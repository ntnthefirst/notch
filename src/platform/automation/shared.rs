//! What every object handed to UI Automation holds on to.

use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::UI::Accessibility::{
    UIA_E_ELEMENTNOTAVAILABLE, UIA_E_ELEMENTNOTENABLED, UIA_E_INVALIDOPERATION,
};
use windows::core::{Error, HRESULT, Result};

use crate::accessibility::{Ask, Key, Refusal, Request, Tree};
use crate::platform::window::WindowId;
use crate::theme::accessibility::REQUESTS_MOST;

/// The latest tree and the requests that wait for the window. The locks
/// are only held to copy a pointer or to add to the list.
pub(super) struct Shared {
    pub(super) window: WindowId,
    /// `None` once the window is gone.
    tree: Mutex<Option<Arc<Tree>>>,
    asked: Mutex<Vec<Request>>,
    /// Lets the window know that something was asked.
    wake: Box<dyn Fn() + Send + Sync>,
}

// Who holds one of the objects can use it, and let go of it, anywhere.
const _: () = {
    const fn on_any_thread<T: Send + Sync>() {}
    on_any_thread::<Shared>();
};

impl Shared {
    pub(super) fn new(window: WindowId, wake: Box<dyn Fn() + Send + Sync>) -> Arc<Self> {
        Arc::new(Self {
            window,
            tree: Mutex::new(Some(Arc::new(Tree::hidden()))),
            asked: Mutex::new(Vec::new()),
            wake,
        })
    }

    /// The latest tree, or the error that says that the window is gone.
    pub(super) fn tree(&self) -> Result<Arc<Tree>> {
        let tree = lock(&self.tree);
        tree.clone()
            .ok_or_else(|| failure(UIA_E_ELEMENTNOTAVAILABLE))
    }

    pub(super) fn set_tree(&self, tree: Arc<Tree>) {
        let mut slot = lock(&self.tree);
        // A window that is gone does not come back.
        if slot.is_some() {
            *slot = Some(tree);
        }
    }

    /// From here on every object says that its element is not there, and
    /// nothing can be asked.
    pub(super) fn close(&self) {
        *lock(&self.tree) = None;
        lock(&self.asked).clear();
    }

    /// Puts what a client asks of the node with `key` on the list.
    pub(super) fn ask(&self, key: Key, ask: Ask<'_>) -> Result<()> {
        let Some(request) = self.tree()?.ask(key, ask).map_err(refused)? else {
            return Ok(());
        };
        {
            let mut asked = lock(&self.asked);
            if asked.len() >= REQUESTS_MOST {
                return Err(failure(UIA_E_INVALIDOPERATION));
            }
            asked.push(request);
        }
        self.wake();
        Ok(())
    }

    pub(super) fn take_requests(&self) -> Vec<Request> {
        mem::take(&mut *lock(&self.asked))
    }

    pub(super) fn wake(&self) {
        (self.wake)();
    }
}

/// Nothing can panic while one of the locks is held; and if it did, a
/// tree or a list is still whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The error UI Automation has for a refusal.
pub(super) fn refused(refusal: Refusal) -> Error {
    match refusal {
        Refusal::Gone => failure(UIA_E_ELEMENTNOTAVAILABLE),
        Refusal::Disabled => failure(UIA_E_ELEMENTNOTENABLED),
        Refusal::Unsupported => failure(UIA_E_INVALIDOPERATION),
        Refusal::Invalid => E_INVALIDARG.into(),
    }
}

/// An error of UI Automation, whose codes the bindings give as numbers.
fn failure(code: u32) -> Error {
    HRESULT(code as i32).into()
}
