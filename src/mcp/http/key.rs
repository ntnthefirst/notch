//! The key to the endpoint. Whoever holds it can use the tools; nobody
//! else gets past the door.

use std::fmt;

use crate::hex;
use crate::phone::token::same_secret;
use crate::platform::random;
use crate::theme::mcp_http::KEY_BYTES;

/// 256 random bits, as hexadecimal digits.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    /// A new key from the random generator of Windows.
    pub fn random() -> windows::core::Result<Self> {
        let mut bytes = [0_u8; KEY_BYTES];
        random::fill(&mut bytes)?;
        Ok(Self(hex::encode(&bytes)))
    }

    /// A key that was written down earlier.
    pub fn from_text(text: &str) -> Option<Self> {
        let bytes = hex::decode(text, 2 * KEY_BYTES)?;
        (bytes.len() == KEY_BYTES).then(|| Self(hex::encode(&bytes)))
    }

    /// The key itself, for the settings of a linked tool and for the
    /// clipboard when the user asks. Not for anything that is logged.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// What a client has to send as its `Authorization`.
    pub fn bearer(&self) -> String {
        format!("Bearer {}", self.0)
    }

    /// Whether this is the `Authorization` of somebody with the key.
    pub fn opens(&self, authorization: &str) -> bool {
        let Some((scheme, key)) = authorization.split_once(' ') else {
            return false;
        };
        scheme.eq_ignore_ascii_case("bearer") && same_secret(&self.0, key.trim_start())
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_256_random_bits() {
        let (one, other) = (Key::random().unwrap(), Key::random().unwrap());
        assert_eq!(one.expose().len(), 64);
        assert!(one != other);
        assert!(Key::from_text(one.expose()).as_ref() == Some(&one));
        for bad in ["", "00", &"0".repeat(63), &"0".repeat(66), &"g".repeat(64)] {
            assert!(Key::from_text(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_the_whole_key_opens() {
        let key = Key::from_text(&"ab".repeat(32)).unwrap();
        assert!(key.opens(&key.bearer()));
        assert!(key.opens(&format!("bearer  {}", key.expose())));
        for wrong in [
            "",
            "Bearer",
            "Bearer ",
            key.expose(),
            &format!("Basic {}", key.expose()),
            &format!("Bearer {}", &key.expose()[1..]),
            &format!("Bearer {}0", key.expose()),
            &format!("Bearer {}", "ac".repeat(32)),
        ] {
            assert!(!key.opens(wrong), "{wrong}");
        }
    }

    #[test]
    fn debug_output_hides_the_key() {
        let key = Key::from_text(&"ab".repeat(32)).unwrap();
        assert_eq!(format!("{key:?}"), "Key(..)");
    }
}
