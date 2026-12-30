//! COM initialisation tied to a value, so it is always undone on the thread
//! that did it.

use std::marker::PhantomData;
use std::sync::OnceLock;

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoIncrementMTAUsage,
    CoInitializeEx, CoUninitialize,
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

/// Keeps the libraries behind COM objects loaded until the process ends.
///
/// Windows unloads them all when the last thread leaves COM. The `windows`
/// crate remembers what makes the objects of a class for as long as the
/// process lives, so the next thread to make one would call into a library
/// that is gone. Call this before making one on a thread that can be the
/// only one in COM and is not the last to be.
pub fn stay_loaded() -> Result<()> {
    static HELD: OnceLock<()> = OnceLock::new();
    if HELD.get().is_none() {
        // SAFETY: the call has no preconditions. What it returns could end
        // the hold, which is meant to last.
        unsafe { CoIncrementMTAUsage() }?;
        // Another thread that came first only means it is held twice.
        let _ = HELD.set(());
    }
    Ok(())
}

/// Whether the calling thread itself takes part in COM. It only asks:
/// joining an apartment to find out would start and end one for the whole
/// process, under the hands of the tests that run beside this one.
#[cfg(test)]
pub fn thread_is_in_com() -> bool {
    use windows::Win32::System::Com::{
        APTTYPE, APTTYPEQUALIFIER, APTTYPEQUALIFIER_IMPLICIT_MTA, CoGetApartmentType,
    };

    let mut kind = APTTYPE::default();
    let mut qualifier = APTTYPEQUALIFIER::default();
    // SAFETY: both pointers are valid for a write during the call.
    let known = unsafe { CoGetApartmentType(&mut kind, &mut qualifier) };
    // A thread that joined nothing is counted in with the free-threaded
    // ones for as long as other threads of the process are.
    known.is_ok() && qualifier != APTTYPEQUALIFIER_IMPLICIT_MTA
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
    fn a_thread_is_in_com_only_for_as_long_as_it_has_an_apartment() {
        for threading in [Threading::Single, Threading::Multi] {
            assert!(!thread_is_in_com());
            let com = Apartment::enter(threading).unwrap();
            assert!(thread_is_in_com());
            // Another thread is not in COM because this one is.
            assert!(!std::thread::spawn(thread_is_in_com).join().unwrap());
            drop(com);
            assert!(!thread_is_in_com());
        }
    }

    #[test]
    fn a_thread_in_the_other_mode_is_left_as_it_is() {
        let outer = Apartment::enter(Threading::Single).unwrap();
        let inner = Apartment::enter(Threading::Multi).unwrap();
        assert!(outer.owns_init);
        assert!(!inner.owns_init);
    }
}
