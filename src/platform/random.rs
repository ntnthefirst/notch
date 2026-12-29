//! Random bytes from the operating system.

use windows::Win32::Security::Cryptography::ProcessPrng;
use windows::core::Result;

/// Fills the buffer with random bytes that are fit for secrets.
pub fn fill(buffer: &mut [u8]) -> Result<()> {
    // SAFETY: the slice is valid for writes over its whole length, and the
    // call writes nowhere else.
    unsafe { ProcessPrng(buffer) }.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buffer_is_filled_with_something_new_each_time() {
        let mut first = [0_u8; 32];
        let mut second = [0_u8; 32];
        fill(&mut first).unwrap();
        fill(&mut second).unwrap();
        assert_ne!(first, [0; 32]);
        assert_ne!(first, second);
    }

    #[test]
    fn an_empty_buffer_is_fine() {
        fill(&mut []).unwrap();
    }
}
