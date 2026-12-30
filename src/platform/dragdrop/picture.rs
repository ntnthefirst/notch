//! The picture that follows the pointer during a drag. The shell draws it.
//!
//! The shell has a single helper for this in the whole process. Asking for
//! `CLSID_DragDropHelper` gives the same object every time, on every
//! thread and in every apartment, and that object keeps one drag in it,
//! without a lock: the picture and its size, the window it is shown in and
//! the data object of the drag. Seen on Windows 11, build 26300, with two
//! threads that shared nothing else:
//!
//! - Both preparing a drag, the helper copied the picture of one with the
//!   size of the other, read and wrote past the end of memory, and brought
//!   the process down inside `shell32`.
//! - A drag that came in on one thread let go of the data object of the
//!   other, and a drag that left on one thread ended that of the other.
//! - A call on one thread waited for the other to handle its messages.
//!
//! So one thread at a time may use the helper. A [`Helper`] is the only
//! way to reach it and holds the turn for as long as anything of its drag
//! can still be in there. The app does all of this on the thread of its
//! window and never notices. Another thread is turned down, not kept
//! waiting: a drag without a picture works just the same.

use std::cell::Cell;
use std::marker::PhantomData;
use std::sync::{Mutex, PoisonError};
use std::thread::{self, ThreadId};

use windows::Win32::Foundation::{ERROR_BUSY, HWND, POINT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject};
use windows::Win32::System::Ole::DROPEFFECT;
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};
use windows::core::{Interface, Result};

/// Whose turn it is to use the one helper of the process.
static HELPER: Turn = Turn::free();

struct Turn(Mutex<Option<Holder>>);

struct Holder {
    thread: ThreadId,
    claims: usize,
}

impl Turn {
    const fn free() -> Self {
        Self(Mutex::new(None))
    }

    /// The turn, when nobody has it or this thread has it already.
    fn claim(&'static self) -> Option<Claim> {
        let mut holder = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let thread = thread::current().id();
        let claims = match &*holder {
            None => 0,
            Some(other) if other.thread != thread => return None,
            Some(own) => own.claims,
        };
        *holder = Some(Holder {
            thread,
            claims: claims + 1,
        });
        Some(Claim {
            turn: self,
            _not_send: PhantomData,
        })
    }
}

/// Holds the turn for the thread that made it. The next thread gets it
/// when the last claim of this one is gone.
struct Claim {
    turn: &'static Turn,
    // The turn belongs to a thread, so a claim must not move to another.
    _not_send: PhantomData<*const ()>,
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut holder = self.turn.0.lock().unwrap_or_else(PoisonError::into_inner);
        *holder = holder.take().and_then(|holder| {
            let claims = holder.claims.checked_sub(1).filter(|left| *left > 0)?;
            Some(Holder { claims, ..holder })
        });
    }
}

/// The helper of the shell, for the one thread that may use it now.
pub(super) struct Helper<T> {
    object: T,
    // Declared last: the turn ends after the object was let go of.
    _claim: Claim,
}

impl<T: Interface> Helper<T> {
    /// Fails with `ERROR_BUSY` while another thread uses the helper. COM
    /// has to be initialised on this thread for as long as this lives.
    pub(super) fn get() -> Result<Self> {
        let claim = HELPER.claim().ok_or(ERROR_BUSY)?;
        // SAFETY: the class id is a valid GUID. Without COM on this thread
        // the call fails.
        let object = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) };
        Ok(Self {
            object: object?,
            _claim: claim,
        })
    }

    pub(super) const fn shell(&self) -> &T {
        &self.object
    }
}

/// Shows the picture that the program a drag came from gave it, while the
/// drag is over our window. What the helper answers is not looked at: a
/// drag without its picture still works.
pub(super) struct Picture {
    helper: Helper<IDropTargetHelper>,
    window: HWND,
    /// The helper holds a drag that came in over our window.
    inside: Cell<bool>,
}

impl Picture {
    /// Nothing when the helper cannot be had. The drags over this window
    /// then simply have no picture.
    pub(super) fn over(window: HWND) -> Option<Self> {
        Some(Self {
            helper: Helper::get().ok()?,
            window,
            inside: Cell::new(false),
        })
    }

    pub(super) fn entered(&self, data: &IDataObject, at: POINT, effect: DROPEFFECT) {
        self.inside.set(true);
        // SAFETY: the helper and the data object are live COM objects, and
        // the point outlives the call.
        let _ = unsafe {
            self.helper
                .shell()
                .DragEnter(self.window, data, &at, effect)
        };
    }

    pub(super) fn moved(&self, at: POINT, effect: DROPEFFECT) {
        // SAFETY: the helper is a live COM object, and the point outlives
        // the call.
        let _ = unsafe { self.helper.shell().DragOver(&at, effect) };
    }

    pub(super) fn left(&self) {
        self.inside.set(false);
        // SAFETY: the helper is a live COM object.
        let _ = unsafe { self.helper.shell().DragLeave() };
    }

    pub(super) fn dropped(&self, data: &IDataObject, at: POINT, effect: DROPEFFECT) {
        self.inside.set(false);
        // SAFETY: as in `entered`.
        let _ = unsafe { self.helper.shell().Drop(data, &at, effect) };
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        // The helper outlives this value. Left with a drag that nobody
        // ends, it would keep the data object until the next drag, when
        // the program behind it, or this thread's part in COM, is gone.
        if self.inside.get() {
            self.left();
        }
    }
}

/// Waits for the turn of this thread and keeps it. Tests run side by side
/// in one process, which the app never does with drags.
#[cfg(all(test, feature = "dev"))]
pub(super) fn wait_for_turn() -> impl Sized {
    use std::time::{Duration, Instant};

    // Only ends a hang; a turn takes a fraction of a second.
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Some(claim) = HELPER.claim() {
            return claim;
        }
        assert!(Instant::now() < deadline, "the turn never came");
        thread::sleep(Duration::from_millis(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn another_thread_gets(turn: &'static Turn) -> bool {
        thread::spawn(|| turn.claim().is_some()).join().unwrap()
    }

    #[test]
    fn one_thread_at_a_time_has_the_turn() {
        static TURN: Turn = Turn::free();
        let claim = TURN.claim().unwrap();
        assert!(!another_thread_gets(&TURN));
        drop(claim);
        assert!(another_thread_gets(&TURN));
        // That thread gave it back.
        assert!(TURN.claim().is_some());
    }

    #[test]
    fn a_thread_keeps_the_turn_until_its_last_claim_is_gone() {
        static TURN: Turn = Turn::free();
        let first = TURN.claim().unwrap();
        let second = TURN.claim().unwrap();
        drop(first);
        assert!(!another_thread_gets(&TURN));
        drop(second);
        assert!(another_thread_gets(&TURN));
    }
}
