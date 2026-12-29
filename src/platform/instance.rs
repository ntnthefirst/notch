//! One running instance per profile, enforced with a named mutex.

use std::os::windows::io::{FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::{HSTRING, Result};

/// Proof that this process is the only instance for its profile. Dropping it
/// lets another instance start.
#[derive(Debug)]
pub struct SingleInstance {
    _mutex: OwnedHandle,
}

#[derive(Debug)]
pub enum Claim {
    /// This process is the instance.
    Held(SingleInstance),
    /// Another process already runs with this profile.
    AlreadyRunning,
}

/// Claims the instance name, or reports that someone else holds it.
pub fn claim(mutex_name: &str) -> Result<Claim> {
    let name = HSTRING::from(mutex_name);
    // SAFETY: `name` is a valid null-terminated string that outlives the
    // call. The error code is read straight after, before any other call
    // on this thread can replace it.
    let (handle, existed) = unsafe {
        let handle = CreateMutexW(None, false, &name)?;
        (handle, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    // SAFETY: the handle was just returned to us and nothing else owns it.
    let mutex = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    if existed {
        // Dropping `mutex` closes our handle to the other instance's mutex.
        return Ok(Claim::AlreadyRunning);
    }
    Ok(Claim::Held(SingleInstance { _mutex: mutex }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_name(tag: &str) -> String {
        format!("Local\\Notch.UnitTest.{tag}.{}", std::process::id())
    }

    #[test]
    fn a_second_claim_sees_the_first() {
        let name = unique_name("second");
        let first = claim(&name).unwrap();
        assert!(matches!(first, Claim::Held(_)));
        assert!(matches!(claim(&name).unwrap(), Claim::AlreadyRunning));
    }

    #[test]
    fn the_name_is_free_again_after_the_holder_is_gone() {
        let name = unique_name("released");
        drop(claim(&name).unwrap());
        assert!(matches!(claim(&name).unwrap(), Claim::Held(_)));
    }

    #[test]
    fn different_names_do_not_block_each_other() {
        let a = claim(&unique_name("a")).unwrap();
        let b = claim(&unique_name("b")).unwrap();
        assert!(matches!(a, Claim::Held(_)));
        assert!(matches!(b, Claim::Held(_)));
    }
}
