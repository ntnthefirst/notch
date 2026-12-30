//! Streams in memory, for the parts of Windows that write to a stream
//! where the app wants the bytes.

use windows::Win32::Foundation::{E_FAIL, E_OUTOFMEMORY};
use windows::Win32::System::Com::{IStream, STREAM_SEEK_END, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, Result};

/// A new stream that keeps what is written to it in memory.
pub fn in_memory() -> Result<IStream> {
    // SAFETY: with no initial content the call has no preconditions.
    unsafe { SHCreateMemStream(None) }.ok_or(Error::from(E_OUTOFMEMORY))
}

/// Everything a stream holds, from its start.
pub fn contents(stream: &IStream) -> Result<Vec<u8>> {
    let mut size = 0;
    // SAFETY: the stream is a live COM object and `size` is a valid place
    // for the position at the end.
    unsafe {
        stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
    }
    let mut bytes = vec![0_u8; usize::try_from(size).map_err(|_| Error::from(E_OUTOFMEMORY))?];
    let mut filled = 0;
    while filled < bytes.len() {
        let rest = &mut bytes[filled..];
        // One call takes at most what fits in its counter; the loop asks
        // for the remainder.
        let wanted = u32::try_from(rest.len()).unwrap_or(u32::MAX);
        let mut got = 0;
        // SAFETY: `rest` is valid for writing `wanted` bytes, and `got`
        // for the number that were written.
        unsafe { stream.Read(rest.as_mut_ptr().cast(), wanted, Some(&mut got)) }.ok()?;
        if got == 0 {
            return Err(E_FAIL.into());
        }
        filled += got as usize;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(stream: &IStream, bytes: &[u8]) {
        let mut written = 0;
        // SAFETY: `bytes` is valid for reading its own length, and
        // `written` for the number that were taken.
        unsafe {
            stream.Write(
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                Some(&mut written),
            )
        }
        .ok()
        .unwrap();
        assert_eq!(written as usize, bytes.len());
    }

    #[test]
    fn a_new_stream_holds_nothing() {
        assert!(contents(&in_memory().unwrap()).unwrap().is_empty());
    }

    #[test]
    fn everything_written_comes_back_wherever_the_stream_stands() {
        let stream = in_memory().unwrap();
        write(&stream, b"first, ");
        write(&stream, b"second");

        assert_eq!(contents(&stream).unwrap(), b"first, second");
        // Reading left the stream at its end. Asking again starts over.
        assert_eq!(contents(&stream).unwrap(), b"first, second");
    }

    #[test]
    fn a_stream_of_a_megabyte_comes_back_whole() {
        let stream = in_memory().unwrap();
        let block: Vec<u8> = (0..=255).cycle().take(64 * 1024).collect();
        for _ in 0..16 {
            write(&stream, &block);
        }
        let all = contents(&stream).unwrap();
        assert_eq!(all.len(), 16 * block.len());
        assert!(all.chunks(block.len()).all(|chunk| chunk == block));
    }
}
