//! The secret in a sharing link. Whoever holds it can reach the session;
//! nobody else gets more than "not found".

use std::fmt;
use std::hint::black_box;

/// Random bits in a token, the same strength as a random UUID.
pub const TOKEN_BITS: u32 = 122;
/// Random bytes a token is made from; the bits beyond 122 are dropped.
pub const RANDOM_BYTES: usize = 16;

const BITS_PER_CHARACTER: u32 = 6;
/// Characters in the text form: 122 bits, six at a time, rounded up.
const CHARACTERS: u32 = TOKEN_BITS.div_ceil(BITS_PER_CHARACTER);
/// Letters, digits, `-` and `_`: all safe in a link without escaping.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A sharing token in its text form.
#[derive(Clone)]
pub struct Token {
    text: String,
}

impl Token {
    /// Makes a token from random bytes, which have to come from the
    /// operating system's generator.
    pub fn from_random(random: [u8; RANDOM_BYTES]) -> Self {
        let bits = u128::from_be_bytes(random) & ((1 << TOKEN_BITS) - 1);
        let text = (0..CHARACTERS)
            .rev()
            .map(|position| {
                let index = (bits >> (position * BITS_PER_CHARACTER)) & 0x3F;
                char::from(ALPHABET[index as usize])
            })
            .collect();
        Self { text }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether a text someone sent is this token.
    pub fn matches(&self, candidate: &str) -> bool {
        same_secret(&self.text, candidate)
    }
}

/// Whether a text someone sent is the secret. Takes the same time for every
/// wrong guess, so the time says nothing about how close it was.
pub fn same_secret(secret: &str, candidate: &str) -> bool {
    let ours = secret.as_bytes();
    let theirs = candidate.as_bytes();
    // The length is no secret; only the content is.
    let mut difference = u8::from(ours.len() != theirs.len());
    for (index, byte) in ours.iter().enumerate() {
        difference |= byte ^ theirs.get(index).copied().unwrap_or(0);
    }
    black_box(difference) == 0
}

impl fmt::Debug for Token {
    /// Never prints the secret, so it cannot end up in a log by accident.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_twenty_one_link_safe_characters() {
        for random in [[0x00; 16], [0xFF; 16], [0xA5; 16]] {
            let token = Token::from_random(random);
            assert_eq!(token.as_str().len(), 21);
            assert!(
                token
                    .as_str()
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
            );
        }
        assert_eq!(Token::from_random([0; 16]).as_str(), "A".repeat(21));
        assert_eq!(
            Token::from_random([0xFF; 16]).as_str(),
            format!("D{}", "_".repeat(20))
        );
    }

    #[test]
    fn exactly_122_bits_decide_the_token() {
        let base = Token::from_random([0; 16]);
        let mut deciding = 0;
        for bit in 0..128 {
            let mut random = [0_u8; 16];
            random[bit / 8] = 0x80 >> (bit % 8);
            if Token::from_random(random).as_str() != base.as_str() {
                deciding += 1;
            }
        }
        assert_eq!(deciding, 122);
    }

    #[test]
    fn different_random_bytes_give_different_tokens() {
        let mut seen = std::collections::HashSet::new();
        for value in 0..=255_u8 {
            let mut random = [0x3C; 16];
            random[15] = value;
            assert!(seen.insert(Token::from_random(random).as_str().to_owned()));
        }
    }

    #[test]
    fn only_the_exact_text_matches() {
        let token = Token::from_random(*b"0123456789abcdef");
        let text = token.as_str().to_owned();
        assert!(token.matches(&text));

        assert!(!token.matches(""));
        assert!(!token.matches(&text[..20]));
        assert!(!token.matches(&format!("{text}A")));
        assert!(!token.matches(&text.to_lowercase()));
        assert!(!token.matches(&format!("{text}\0")));
        assert!(!token.matches(&"A".repeat(21)));
        assert!(!token.matches(&"A".repeat(100_000)));
        for index in 0..text.len() {
            let mut wrong = text.clone().into_bytes();
            wrong[index] ^= 1;
            assert!(!token.matches(&String::from_utf8(wrong).unwrap()));
        }
    }

    #[test]
    fn debug_output_hides_the_secret() {
        let token = Token::from_random([7; 16]);
        assert!(!format!("{token:?}").contains(token.as_str()));
    }
}
