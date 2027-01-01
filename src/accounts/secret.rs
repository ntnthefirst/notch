//! The password of an account, and the header that is made of it.

use std::fmt;
use std::sync::Arc;

use windows::core::Result;

use crate::platform::protect::{self, Plain};

/// The longest password that is taken, in bytes.
pub const MAX_SECRET_BYTES: usize = 512;
/// The longest name to sign in with, in bytes.
pub const MAX_USER_BYTES: usize = 320;

/// Something only the user and the server know. Copies share the one place
/// in memory it is at, which is wiped when the last of them goes. It is
/// never printed; on disk it only exists sealed.
#[derive(Clone)]
pub struct Secret(Arc<Plain>);

impl Secret {
    /// A password as it was typed or pasted, without the blanks around it.
    /// `None` when there is nothing left, or something no password holds.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let fits = !text.is_empty() && text.len() <= MAX_SECRET_BYTES;
        (fits && !text.chars().any(char::is_control))
            .then(|| Self(Arc::new(Plain::from(text.as_bytes().to_vec()))))
    }

    fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The password, encrypted for the signed-in user.
    pub fn seal(&self) -> Result<Vec<u8>> {
        protect::seal(self.bytes())
    }

    /// The password that [`Secret::seal`] encrypted, or `None` when it was
    /// sealed by somebody else or is no password.
    pub fn open(sealed: &[u8]) -> Option<Self> {
        let plain = protect::open(sealed).ok()?;
        Self::new(std::str::from_utf8(&plain).ok()?)
    }
}

impl PartialEq for Secret {
    fn eq(&self, other: &Self) -> bool {
        self.bytes() == other.bytes()
    }
}

impl Eq for Secret {}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// What shows a server who is asking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Credential {
    /// A password made for this app, sent with the name of the user.
    Password(Secret),
    /// What a sign-in in the browser gives. No provider in the list uses it
    /// yet: Google and Microsoft would.
    Bearer(Secret),
}

impl Credential {
    /// The value of the `Authorization` header. It is wiped when dropped.
    pub fn header(&self, user: &str) -> Plain {
        match self {
            Self::Password(password) => {
                let mut both = Vec::with_capacity(user.len() + 1 + password.bytes().len());
                both.extend_from_slice(user.as_bytes());
                both.push(b':');
                both.extend_from_slice(password.bytes());
                let both = Plain::from(both);
                Plain::from(base64(b"Basic ", &both))
            }
            Self::Bearer(token) => Plain::from([b"Bearer ".as_slice(), token.bytes()].concat()),
        }
    }
}

/// `prefix`, and `bytes` in base64 behind it. Made in one go: a buffer that
/// grows would leave pieces of the password behind.
fn base64(prefix: &[u8], bytes: &[u8]) -> Vec<u8> {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(prefix.len() + bytes.len().div_ceil(3) * 4);
    out.extend_from_slice(prefix);
    for group in bytes.chunks(3) {
        let byte = |at: usize| u32::from(group.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for digit in 0..4 {
            let index = (bits >> (18 - 6 * digit)) as usize & 63;
            let known = digit <= group.len();
            out.push(if known { DIGITS[index] } else { b'=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: &[u8]) -> &str {
        std::str::from_utf8(bytes).unwrap()
    }

    #[test]
    fn base64_is_as_the_standard_has_it() {
        for (plain, coded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(text(&base64(b"", plain.as_bytes())), coded);
        }
        assert_eq!(text(&base64(b"", &[0xfb, 0xff, 0xfe])), "+//+");
    }

    #[test]
    fn a_password_becomes_the_header_of_basic_sign_in() {
        // The example of RFC 7617.
        let password = Credential::Password(Secret::new("open sesame").unwrap());
        assert_eq!(
            text(&password.header("Aladdin")),
            "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ=="
        );
        let token = Credential::Bearer(Secret::new("abc.def").unwrap());
        assert_eq!(text(&token.header("niemand")), "Bearer abc.def");
    }

    #[test]
    fn what_is_typed_is_trimmed_and_checked() {
        assert_eq!(Secret::new("  ab-cd \r\n"), Secret::new("ab-cd"));
        assert!(Secret::new(" \t ").is_none());
        assert!(Secret::new("a\nb").is_none());
        assert!(Secret::new(&"a".repeat(MAX_SECRET_BYTES + 1)).is_none());
        assert!(Secret::new("gehe im").is_some());
    }

    #[test]
    fn a_secret_is_sealed_and_never_printed() {
        let secret = Secret::new("hunter2-hunter2").unwrap();
        let sealed = secret.seal().unwrap();
        assert!(!String::from_utf8_lossy(&sealed).contains("hunter2"));
        assert_eq!(Secret::open(&sealed), Some(secret.clone()));
        assert!(Secret::open(b"something else").is_none());
        let shown = format!("{secret:?} {:?}", Credential::Password(secret.clone()));
        assert!(!shown.contains("hunter2"));
    }
}
