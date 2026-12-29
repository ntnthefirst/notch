//! COM initialisation tied to a value, so it is always undone on the thread
//! that did it.

use std::marker::PhantomData;

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoInitializeEx,
    CoUninitialize,
};
use windows::core::Result;

/// How a thread takes part in COM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threading {
    /// For a thread with a message loop, such as the one that owns windows.
    Single,
    /// For worker threads.
    Multi,
}

/// COM is usable on the current thread for as long as this value lives.
///
/// Keep it alive longer than every COM object created on the thread.
pub struct Apartment {
    owns_init: bool,
    // COM must be uninitialised on the thread that initialised it.
    _not_send: PhantomData<*const ()>,
}

impl Apartment {
    pub fn enter(threading: Threading) -> Result<Self> {
        let flags = match threading {
            Threading::Single => COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            Threading::Multi => COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE,
        };
        // SAFETY: CoInitializeEx has no preconditions. The balancing
        // CoUninitialize runs in Drop, on this thread, as the type is !Send.
        let result = unsafe { CoInitializeEx(None, flags) };
        if result == RPC_E_CHANGED_MODE {
            // Someone else set this thread up in the other mode. COM works,
            // but that initialisation is theirs to undo, not ours.
            return Ok(Self::new(false));
        }
        result.ok()?;
        Ok(Self::new(true))
    }

    fn new(owns_init: bool) -> Self {
        Self {
            owns_init,
            _not_send: PhantomData,
        }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.owns_init {
            // SAFETY: balances the successful CoInitializeEx in `enter`, on
            // the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entering_twice_on_one_thread_is_fine() {
        let first = Apartment::enter(Threading::Multi).unwrap();
        let second = Apartment::enter(Threading::Multi).unwrap();
        assert!(first.owns_init);
        assert!(second.owns_init);
    }

    #[test]
    fn a_thread_in_the_other_mode_is_left_as_it_is() {
        let outer = Apartment::enter(Threading::Single).unwrap();
        let inner = Apartment::enter(Threading::Multi).unwrap();
        assert!(outer.owns_init);
        assert!(!inner.owns_init);
    }
}
