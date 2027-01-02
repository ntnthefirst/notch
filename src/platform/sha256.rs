//! SHA-256, by the cryptography that ships with Windows.

use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash,
    BCryptFinishHash, BCryptHashData,
};
use windows::core::Result;

/// The sum of everything that was added.
#[derive(Debug)]
pub struct Sha256 {
    hash: BCRYPT_HASH_HANDLE,
}

impl Sha256 {
    pub fn new() -> Result<Self> {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        // SAFETY: the algorithm is one of the constant handles of Windows,
        // `hash` is a valid place for the new handle, and without a buffer
        // or a key Windows takes care of the memory itself.
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, None, None, 0) }.ok()?;
        Ok(Self { hash })
    }

    pub fn add(&mut self, bytes: &[u8]) -> Result<()> {
        // SAFETY: the handle is open, as `self` owns it, and the slice is
        // only read.
        unsafe { BCryptHashData(self.hash, bytes, 0) }.ok()
    }

    pub fn finish(self) -> Result<[u8; 32]> {
        let mut sum = [0_u8; 32];
        // SAFETY: the handle is open and the buffer has the size of the
        // sum. The handle is not used after this, only destroyed.
        unsafe { BCryptFinishHash(self.hash, &mut sum, 0) }.ok()?;
        Ok(sum)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and is destroyed once, here.
        let _ = unsafe { BCryptDestroyHash(self.hash) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex;

    fn sum(pieces: &[&[u8]]) -> String {
        let mut sum = Sha256::new().unwrap();
        for piece in pieces {
            sum.add(piece).unwrap();
        }
        hex::encode(&sum.finish().unwrap())
    }

    #[test]
    fn the_sums_are_those_of_the_standard() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let long = "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1";
        assert_eq!(sum(&[]), empty);
        assert_eq!(sum(&[b"abc"]), abc);
        assert_eq!(
            sum(&[b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"]),
            long
        );
    }

    #[test]
    fn it_makes_no_difference_in_which_pieces_it_comes() {
        let bytes = crate::testing::noise(200_000, 5);
        let pieces: Vec<&[u8]> = bytes.chunks(777).collect();
        assert_eq!(sum(&pieces), sum(&[&bytes]));
        assert_eq!(sum(&[b"", b"abc", b""]), sum(&[b"abc"]));
    }
}
