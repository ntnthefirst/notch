//! Message framing: four bytes of length, lowest byte first, then that many
//! bytes of message.
//!
//! The length is checked before anything is read or allocated for it, so a
//! header that claims gigabytes costs four bytes.

use std::io::{self, Read, Write};

use crate::theme::ai::FRAME_MAX_BYTES;

const HEADER_BYTES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// The message is longer than [`FRAME_MAX_BYTES`].
    TooLarge,
    /// The other side stopped in the middle, or the wait ran out.
    Io(io::ErrorKind),
}

/// Writes one message, header and all, in a single write.
pub fn write(out: &mut impl Write, message: &[u8]) -> Result<(), FrameError> {
    let length = u32::try_from(message.len())
        .ok()
        .filter(|_| message.len() <= FRAME_MAX_BYTES)
        .ok_or(FrameError::TooLarge)?;
    let mut frame = Vec::with_capacity(HEADER_BYTES + message.len());
    frame.extend_from_slice(&length.to_le_bytes());
    frame.extend_from_slice(message);
    out.write_all(&frame)
        .map_err(|error| FrameError::Io(error.kind()))
}

/// Reads one message.
pub fn read(input: &mut impl Read) -> Result<Vec<u8>, FrameError> {
    let failed = |error: io::Error| FrameError::Io(error.kind());
    let mut header = [0_u8; HEADER_BYTES];
    input.read_exact(&mut header).map_err(failed)?;
    let length = u32::from_le_bytes(header) as usize;
    if length > FRAME_MAX_BYTES {
        return Err(FrameError::TooLarge);
    }
    let mut message = vec![0_u8; length];
    input.read_exact(&mut message).map_err(failed)?;
    Ok(message)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn framed(message: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        write(&mut out, message).unwrap();
        out
    }

    #[test]
    fn a_message_comes_back_as_it_went_in() {
        for message in [&b""[..], b"x", b"{\"kind\":\"done\"}", &[0, 255, 10, 13]] {
            let bytes = framed(message);
            assert_eq!(bytes.len(), HEADER_BYTES + message.len());
            assert_eq!(read(&mut Cursor::new(bytes)).unwrap(), message);
        }
    }

    #[test]
    fn messages_follow_each_other_without_a_gap() {
        let mut stream = framed(b"one");
        stream.extend(framed(b"two"));
        let mut cursor = Cursor::new(stream);
        assert_eq!(read(&mut cursor).unwrap(), b"one");
        assert_eq!(read(&mut cursor).unwrap(), b"two");
        assert_eq!(
            read(&mut cursor),
            Err(FrameError::Io(io::ErrorKind::UnexpectedEof))
        );
    }

    #[test]
    fn the_largest_message_fits_and_one_byte_more_does_not() {
        let largest = vec![7_u8; FRAME_MAX_BYTES];
        assert_eq!(read(&mut Cursor::new(framed(&largest))).unwrap(), largest);

        let too_large = vec![7_u8; FRAME_MAX_BYTES + 1];
        let mut out = Vec::new();
        assert_eq!(write(&mut out, &too_large), Err(FrameError::TooLarge));
        assert!(out.is_empty());
    }

    #[test]
    fn a_header_that_claims_too_much_is_refused_before_reading_on() {
        let mut stream = (FRAME_MAX_BYTES as u32 + 1).to_le_bytes().to_vec();
        stream.extend_from_slice(b"rest");
        let mut cursor = Cursor::new(stream);
        assert_eq!(read(&mut cursor), Err(FrameError::TooLarge));
        assert_eq!(cursor.position(), HEADER_BYTES as u64);

        let huge = u32::MAX.to_le_bytes().to_vec();
        assert_eq!(read(&mut Cursor::new(huge)), Err(FrameError::TooLarge));
    }

    #[test]
    fn a_message_that_stops_early_is_an_error() {
        let whole = framed(b"complete");
        for cut in 0..whole.len() {
            let mut cursor = Cursor::new(&whole[..cut]);
            assert_eq!(
                read(&mut cursor),
                Err(FrameError::Io(io::ErrorKind::UnexpectedEof)),
                "cut at {cut}"
            );
        }
    }
}
