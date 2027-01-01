//! A flag that one thread sets and another waits for, also across two
//! processes when it has a name.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
};
use windows::core::{Error, HSTRING, PCWSTR, Result};

/// An event that clears itself when a wait takes it.
#[derive(Debug)]
pub struct Event {
    handle: OwnedHandle,
}

/// What ended a wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woken {
    /// The event at this position in the list was set.
    By(usize),
    TimedOut,
}

impl Event {
    /// A new event that is not set.
    pub fn new() -> Result<Self> {
        // SAFETY: no security attributes and no name are valid arguments;
        // the call has no other preconditions.
        let handle = unsafe { CreateEventW(None, false, false, PCWSTR::null()) }?;
        // SAFETY: the handle was just returned to us and nothing else owns
        // it.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        Ok(Self { handle })
    }

    /// The same, for another process of this user to set by its name.
    /// Fails when there is one by that name.
    pub fn named(name: &str) -> Result<Self> {
        let name = HSTRING::from(name);
        // SAFETY: the name is null-terminated and outlives the call. The
        // error code is read straight after, before another call on this
        // thread can replace it.
        let (handle, existed) = unsafe {
            let handle = CreateEventW(None, false, false, &name)?;
            (handle, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        // SAFETY: as in `new`.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        if existed {
            return Err(Error::from(ERROR_ALREADY_EXISTS));
        }
        Ok(Self { handle })
    }

    /// Opens the event that another process made by this name.
    pub fn open(name: &str) -> Result<Self> {
        let name = HSTRING::from(name);
        // SAFETY: the name is null-terminated and outlives the call.
        let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &name) }?;
        // SAFETY: as in `new`.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        Ok(Self { handle })
    }

    pub fn set(&self) -> Result<()> {
        // SAFETY: the handle is a live event for as long as `self` lives.
        unsafe { SetEvent(self.raw()) }
    }

    pub(super) fn raw(&self) -> HANDLE {
        HANDLE(self.handle.as_raw_handle())
    }
}

/// Sleeps until one of the events is set, or until the time is up. With
/// no time it sleeps for as long as it takes. When several are set, the
/// first in the list is reported and the others stay set.
pub fn wait_any(events: &[&Event], timeout_ms: Option<u32>) -> Result<Woken> {
    let handles: Vec<HANDLE> = events.iter().map(|event| event.raw()).collect();
    let timeout = timeout_ms.unwrap_or(INFINITE);
    // SAFETY: every handle is a live event, borrowed for the whole call.
    let result = unsafe { WaitForMultipleObjects(&handles, false, timeout) };
    if result == WAIT_TIMEOUT {
        return Ok(Woken::TimedOut);
    }
    let position = result.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
    if position < handles.len() {
        Ok(Woken::By(position))
    } else {
        Err(Error::from_win32())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;

    use super::*;

    #[test]
    fn an_event_that_is_not_set_lets_the_wait_time_out() {
        let event = Event::new().unwrap();
        assert_eq!(wait_any(&[&event], Some(0)).unwrap(), Woken::TimedOut);
    }

    #[test]
    fn a_set_event_ends_one_wait_and_clears_itself() {
        let event = Event::new().unwrap();
        event.set().unwrap();
        assert_eq!(wait_any(&[&event], Some(0)).unwrap(), Woken::By(0));
        assert_eq!(wait_any(&[&event], Some(0)).unwrap(), Woken::TimedOut);
    }

    #[test]
    fn the_wait_tells_which_event_was_set() {
        let first = Event::new().unwrap();
        let second = Event::new().unwrap();
        second.set().unwrap();
        assert_eq!(wait_any(&[&first, &second], Some(0)).unwrap(), Woken::By(1));
        first.set().unwrap();
        second.set().unwrap();
        assert_eq!(wait_any(&[&first, &second], Some(0)).unwrap(), Woken::By(0));
        assert_eq!(wait_any(&[&first, &second], Some(0)).unwrap(), Woken::By(1));
    }

    #[test]
    fn an_event_with_a_name_is_set_from_elsewhere() {
        let name = format!("Local\\Notch.UnitTest.Event.{}", std::process::id());
        assert!(Event::open(&name).is_err());
        let event = Event::named(&name).unwrap();
        assert!(Event::named(&name).is_err());
        Event::open(&name).unwrap().set().unwrap();
        assert_eq!(wait_any(&[&event], Some(0)).unwrap(), Woken::By(0));
        drop(event);
        assert!(Event::open(&name).is_err());
    }

    #[test]
    fn another_thread_can_end_a_wait_without_a_time_limit() {
        let event = Arc::new(Event::new().unwrap());
        let setter = Arc::clone(&event);
        let thread = thread::spawn(move || setter.set().unwrap());
        assert_eq!(wait_any(&[&event], None).unwrap(), Woken::By(0));
        thread.join().unwrap();
    }

    #[test]
    fn waiting_for_nothing_is_an_error_not_a_hang() {
        assert!(wait_any(&[], Some(0)).is_err());
    }
}
