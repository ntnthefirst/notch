//! Reading a stream as lines without ever holding more than the limit.
//!
//! A client that sends a line without an end must not be able to fill the
//! memory. A line past the limit is thrown away as it comes in and
//! reported once it ends; the lines after it are read as usual.

use std::io::Read;

const CHUNK_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Message(String),
    /// A line longer than the limit. Its content is gone.
    TooLong,
    /// A line that is not UTF-8.
    Garbled,
}

pub struct Lines<R> {
    input: R,
    chunk: Vec<u8>,
    /// What of `chunk` is still to be looked at.
    next: usize,
    filled: usize,
    line: Vec<u8>,
    skipping: bool,
    ended: bool,
    max_bytes: usize,
}

impl<R: Read> Lines<R> {
    pub fn new(input: R, max_bytes: usize) -> Self {
        Self {
            input,
            chunk: vec![0; CHUNK_BYTES],
            next: 0,
            filled: 0,
            line: Vec::new(),
            skipping: false,
            ended: false,
            max_bytes,
        }
    }

    /// The next line that has something in it. Nothing once the stream
    /// has ended or failed.
    pub fn next_line(&mut self) -> Option<Line> {
        loop {
            if self.next == self.filled && !self.refill() {
                // A last line without a line end still counts.
                return self.finish();
            }
            let rest = &self.chunk[self.next..self.filled];
            let end = rest.iter().position(|byte| *byte == b'\n');
            let part = &rest[..end.unwrap_or(rest.len())];
            if !self.skipping {
                if self.line.len() + part.len() > self.max_bytes {
                    self.skipping = true;
                    self.line = Vec::new();
                } else {
                    self.line.extend_from_slice(part);
                }
            }
            self.next += part.len() + usize::from(end.is_some());
            if end.is_some()
                && let Some(line) = self.finish()
            {
                return Some(line);
            }
        }
    }

    /// Reads more. False when there is no more.
    fn refill(&mut self) -> bool {
        if self.ended {
            return false;
        }
        self.next = 0;
        self.filled = loop {
            match self.input.read(&mut self.chunk) {
                Ok(read) => break read,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break 0,
            }
        };
        self.ended = self.filled == 0;
        !self.ended
    }

    /// Ends the line that was being gathered. Nothing for a blank line.
    fn finish(&mut self) -> Option<Line> {
        let bytes = std::mem::take(&mut self.line);
        if std::mem::take(&mut self.skipping) {
            return Some(Line::TooLong);
        }
        match String::from_utf8(bytes) {
            Ok(text) if text.trim().is_empty() => None,
            Ok(text) => Some(Line::Message(text)),
            Err(_) => Some(Line::Garbled),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor};

    use super::*;

    fn all(input: &[u8], max_bytes: usize) -> Vec<Line> {
        let mut lines = Lines::new(Cursor::new(input.to_vec()), max_bytes);
        std::iter::from_fn(|| lines.next_line()).collect()
    }

    fn message(text: &str) -> Line {
        Line::Message(text.to_owned())
    }

    #[test]
    fn lines_come_out_one_by_one_without_their_endings() {
        assert_eq!(
            all(b"one\ntwo\r\nthree", 100),
            [message("one"), message("two\r"), message("three")]
        );
        assert_eq!(all(b"", 100), []);
        assert_eq!(all(b"\n\n  \n\r\n", 100), []);
        assert_eq!(all(b"\n\nx\n\n", 100), [message("x")]);
    }

    #[test]
    fn a_line_at_the_limit_fits_and_one_byte_more_does_not() {
        assert_eq!(all(b"12345\n", 5), [message("12345")]);
        assert_eq!(all(b"123456\n", 5), [Line::TooLong]);
        assert_eq!(all(b"123456", 5), [Line::TooLong]);
    }

    #[test]
    fn after_a_line_that_is_too_long_reading_goes_on() {
        let mut input = vec![b'x'; 100_000];
        input.extend_from_slice(b"\nok\n");
        input.extend(vec![b'y'; 50_000]);
        input.extend_from_slice(b"\nlast");
        assert_eq!(
            all(&input, 1_000),
            [Line::TooLong, message("ok"), Line::TooLong, message("last")]
        );
    }

    #[test]
    fn bytes_that_are_not_text_are_reported_and_do_not_stop_the_reader() {
        assert_eq!(
            all(b"\xff\xfe\nfine\n\xc3\n", 100),
            [Line::Garbled, message("fine"), Line::Garbled]
        );
    }

    /// Hands out its bytes a few at a time, the way a pipe may.
    struct Trickle {
        bytes: Vec<u8>,
        at: usize,
        step: usize,
    }

    impl Read for Trickle {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.step.min(self.bytes.len() - self.at).min(buffer.len());
            buffer[..count].copy_from_slice(&self.bytes[self.at..self.at + count]);
            self.at += count;
            Ok(count)
        }
    }

    #[test]
    fn a_line_that_arrives_in_pieces_is_put_together() {
        let text = "caf\u{e9} \u{2014} one\nsecond line\n".repeat(50);
        for step in [1, 2, 3, 7, 4096] {
            let input = Trickle {
                bytes: text.clone().into_bytes(),
                at: 0,
                step,
            };
            let mut lines = Lines::new(input, 100);
            let read: Vec<Line> = std::iter::from_fn(|| lines.next_line()).collect();
            assert_eq!(read.len(), 100, "step {step}");
            assert_eq!(read[0], message("caf\u{e9} \u{2014} one"));
            assert_eq!(read[99], message("second line"));
        }
    }

    #[test]
    fn a_stream_that_fails_ends_quietly() {
        struct Failing(bool);
        impl Read for Failing {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                if std::mem::replace(&mut self.0, true) {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                buffer[..4].copy_from_slice(b"hi\nx");
                Ok(4)
            }
        }
        let mut lines = Lines::new(Failing(false), 100);
        assert_eq!(lines.next_line(), Some(message("hi")));
        assert_eq!(lines.next_line(), Some(message("x")));
        assert_eq!(lines.next_line(), None);
        assert_eq!(lines.next_line(), None);
    }

    #[test]
    fn the_memory_held_never_passes_the_limit() {
        let input = Trickle {
            bytes: vec![b'x'; 2_000_000],
            at: 0,
            step: 4096,
        };
        let mut lines = Lines::new(input, 1_000);
        assert_eq!(lines.next_line(), Some(Line::TooLong));
        assert!(lines.line.capacity() <= 1_000 + CHUNK_BYTES);
    }
}
