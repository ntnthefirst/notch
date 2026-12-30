//! OLE initialisation tied to a value, so it is always undone on the
//! thread that did it.

use std::marker::PhantomData;

use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::core::Result;

/// Drag and drop is usable on the current thread for as long as this
/// value lives.
///
/// OLE needs a thread that runs a message loop and takes part in COM on
/// its own, which is what the window thread is. A worker thread set up
/// for free threading is refused. Windows counts initialisations per
/// thread, so several of these values on one thread are fine.
pub struct Ole {
    // OLE must be uninitialised on the thread that initialised it.
    _not_send: PhantomData<*const ()>,
}

impl Ole {
    pub fn initialise() -> Result<Self> {
        // SAFETY: the call has no preconditions; the reserved argument
        // must be null. Every success, also the one that says OLE was
        // initialised already, is balanced by the OleUninitialize in
        // Drop, on this thread, as the type is !Send.
        unsafe { OleInitialize(None) }?;
        Ok(Self {
            _not_send: PhantomData,
        })
    }
}

impl Drop for Ole {
    fn drop(&mut self) {
        // SAFETY: balances the successful OleInitialize in `initialise`,
        // on the same thread.
        unsafe { OleUninitialize() };
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;

    use super::super::tests::thread_is_in_com;
    use super::*;
    use crate::platform::com::{Apartment, Threading};

    #[test]
    fn everything_is_undone_when_the_value_is_dropped() {
        assert!(!thread_is_in_com());
        let ole = Ole::initialise().unwrap();
        assert!(thread_is_in_com());
        drop(ole);
        assert!(!thread_is_in_com());
    }

    #[test]
    fn several_on_one_thread_are_counted() {
        let first = Ole::initialise().unwrap();
        let second = Ole::initialise().unwrap();
        drop(first);
        assert!(thread_is_in_com());
        drop(second);
        assert!(!thread_is_in_com());
    }

    #[test]
    fn it_works_on_a_thread_that_is_in_com_already() {
        let com = Apartment::enter(Threading::Single).unwrap();
        let ole = Ole::initialise().unwrap();
        drop(ole);
        // The apartment the thread had before is still there.
        assert!(thread_is_in_com());
        drop(com);
        assert!(!thread_is_in_com());
    }

    #[test]
    fn a_free_threaded_thread_is_refused_and_left_as_it_was() {
        let com = Apartment::enter(Threading::Multi).unwrap();
        let refused = Ole::initialise().map(drop).unwrap_err();
        assert_eq!(refused.code(), RPC_E_CHANGED_MODE);
        drop(com);
        // Nothing of the refused attempt stayed behind: the thread can
        // still join an apartment of the other kind.
        let again = Apartment::enter(Threading::Single).unwrap();
        let ole = Ole::initialise().unwrap();
        drop(ole);
        drop(again);
    }
}
