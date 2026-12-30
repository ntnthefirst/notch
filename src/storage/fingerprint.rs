//! A number that stands for some bytes.

/// A fingerprint of `bytes` that is the same on every run and in every
/// version of the app, so it can be kept in a file. It tells content
/// apart; it is no protection against someone who sets out to forge it.
///
/// This is FNV-1a, 64 bits: tiny and good enough for that.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    const START: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(START, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_is_the_published_one() {
        // The test values that come with the algorithm.
        assert_eq!(fingerprint(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fingerprint(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fingerprint(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn one_changed_byte_gives_another_fingerprint() {
        assert_ne!(
            fingerprint(b"{\"id\":\"a\"}"),
            fingerprint(b"{\"id\":\"b\"}")
        );
        assert_ne!(fingerprint(b"ab"), fingerprint(b"ba"));
    }
}
