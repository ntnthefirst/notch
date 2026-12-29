//! Who this process runs as, and keeping a kernel object to that user.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{E_FAIL, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, OpenProcessToken};
use windows::core::{Error, HSTRING, PWSTR, Result};

/// The sign-in session this process belongs to. Two people signed in to
/// one PC are in different sessions.
pub fn session_id() -> u32 {
    let mut session = 0;
    // SAFETY: `session` is valid for the write, and the process id is our
    // own, so it cannot have ended.
    let found = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    // Without an answer every process of this user still agrees on zero.
    if found.is_ok() { session } else { 0 }
}

/// The user this process runs as, in the text form of a security id.
pub fn user_sid() -> Result<String> {
    let mut raw = HANDLE::default();
    // SAFETY: the pseudo handle of the current process is always valid and
    // `raw` is valid for the write.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) }?;
    // SAFETY: the call succeeded, so `raw` is an open handle nobody else
    // owns.
    let token = unsafe { OwnedHandle::from_raw_handle(raw.0) };
    let token = HANDLE(token.as_raw_handle());

    let mut size = 0_u32;
    // SAFETY: without a buffer the call only writes the size it needs.
    // It fails by design; the size is what matters.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut size) };
    // Eight-byte elements keep the buffer aligned for the structure, which
    // starts with a pointer.
    let mut buffer = vec![0_u64; (size as usize).div_ceil(8)];
    // SAFETY: the buffer is at least `size` bytes and outlives the call.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size,
            &mut size,
        )
    }?;
    // SAFETY: the call succeeded, so the buffer starts with a TOKEN_USER
    // whose pointer leads into the same buffer, which is still alive.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    sid_text(user.User.Sid)
}

/// The owner of a kernel object, in the text form of a security id.
pub fn owner_sid(object: HANDLE) -> Result<String> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `object` is an open handle for as long as the caller's
    // borrow lasts, and both outputs are valid for the write.
    let status = unsafe {
        GetSecurityInfo(
            object,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut descriptor),
        )
    };
    status.ok()?;
    // `owner` points into `descriptor`, so it is read before that is freed.
    let text = sid_text(owner);
    // SAFETY: the call allocated `descriptor` for us to free, and nothing
    // points into it any more.
    unsafe { LocalFree(HLOCAL(descriptor.0)) };
    text
}

fn sid_text(sid: PSID) -> Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: `sid` is a valid security id for the length of the call and
    // `text` is valid for the write.
    unsafe { ConvertSidToStringSidW(sid, &mut text) }?;
    // SAFETY: on success `text` is a null-terminated string that we own.
    let string = unsafe { text.to_string() };
    // SAFETY: the call allocated `text` for us to free; it was copied above
    // and is not used after this.
    unsafe { LocalFree(HLOCAL(text.0.cast())) };
    // A security id is plain ASCII, so this cannot fail in practice.
    string.map_err(|_| Error::from(E_FAIL))
}

/// Security attributes that give a new kernel object to the current user
/// and to nobody else.
pub struct OwnerOnly {
    descriptor: PSECURITY_DESCRIPTOR,
}

impl OwnerOnly {
    pub fn new() -> Result<Self> {
        let sid = user_sid()?;
        // Owner: this user. Access: everything for this user, nothing for
        // anyone else, and nothing inherited from elsewhere.
        let rules = HSTRING::from(format!("O:{sid}D:P(A;;GA;;;{sid})"));
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `rules` is a valid null-terminated string and
        // `descriptor` is valid for the write.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &rules,
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }?;
        Ok(Self { descriptor })
    }

    /// The attributes to create an object with. They point into this
    /// value, so it has to stay alive until the object exists.
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.descriptor.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated for us in `new` and is not
        // used after this.
        unsafe { LocalFree(HLOCAL(self.descriptor.0)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_has_a_security_id() {
        let sid = user_sid().unwrap();
        assert!(sid.starts_with("S-1-"), "{sid}");
        assert_eq!(user_sid().unwrap(), sid);
    }

    #[test]
    fn owner_only_attributes_can_be_made() {
        let security = OwnerOnly::new().unwrap();
        let attributes = security.attributes();
        assert!(!attributes.lpSecurityDescriptor.is_null());
        assert!(!attributes.bInheritHandle.as_bool());
    }

    #[test]
    fn the_session_is_the_same_each_time() {
        assert_eq!(session_id(), session_id());
    }
}
