//! Whether a file is a program that Windows can run here in place of this
//! one: a 64-bit one for this kind of processor, with windows and without
//! a console. It says nothing about who made it.

/// How much of a file is looked at. The head of a program fits in it with
/// room to spare.
pub const HEAD_BYTES: usize = 4096;

/// Where the DOS header says where the real one is.
const START_AT: usize = 0x3C;
/// From that start: the signature, then the file header, then the optional
/// one.
const MACHINE: usize = 4;
const FLAGS: usize = 22;
const KIND: usize = 24;
const SUBSYSTEM: usize = KIND + 68;

const X64: u16 = 0x8664;
const IS_PROGRAM: u16 = 0x0002;
const IS_LIBRARY: u16 = 0x2000;
const PE32_PLUS: u16 = 0x020B;
const WITH_WINDOWS: u16 = 2;

/// Looks at the first [`HEAD_BYTES`] of a file, or all of a shorter one.
pub fn is_ours_to_run(head: &[u8]) -> bool {
    let reads = || {
        let start = u32::from_le_bytes(head.get(START_AT..)?.first_chunk().copied()?);
        let pe = head.get(usize::try_from(start).ok()?..)?;
        let word = |at: usize| Some(u16::from_le_bytes(*pe.get(at..)?.first_chunk()?));
        let flags = word(FLAGS)?;
        Some(
            head.starts_with(b"MZ")
                && pe.starts_with(b"PE\0\0")
                && word(MACHINE)? == X64
                && flags & IS_PROGRAM != 0
                && flags & IS_LIBRARY == 0
                && word(KIND)? == PE32_PLUS
                && word(SUBSYSTEM)? == WITH_WINDOWS,
        )
    };
    reads().unwrap_or(false)
}

/// The smallest head that passes, for tests that need no real program.
#[cfg(any(test, feature = "dev"))]
pub fn made_up_head() -> Vec<u8> {
    let start = 0x80;
    let mut head = vec![0_u8; 512];
    let mut put = |at: usize, bytes: &[u8]| head[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, b"MZ");
    put(START_AT, &(start as u32).to_le_bytes());
    put(start, b"PE\0\0");
    put(start + MACHINE, &X64.to_le_bytes());
    put(start + FLAGS, &IS_PROGRAM.to_le_bytes());
    put(start + KIND, &PE32_PLUS.to_le_bytes());
    put(start + SUBSYSTEM, &WITH_WINDOWS.to_le_bytes());
    head
}

#[cfg(test)]
mod tests {
    use super::*;

    const PE: usize = 0x80;

    fn with(at: usize, value: u16) -> Vec<u8> {
        let mut head = made_up_head();
        head[at..at + 2].copy_from_slice(&value.to_le_bytes());
        head
    }

    #[test]
    fn a_program_with_windows_for_this_processor_passes() {
        assert!(is_ours_to_run(&made_up_head()));
        // This test is one of them, but for its console.
        let own = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let mut own = own[..HEAD_BYTES].to_vec();
        let start = u32::from_le_bytes(own[START_AT..START_AT + 4].try_into().unwrap());
        let subsystem = start as usize + SUBSYSTEM;
        assert_eq!(own[subsystem..subsystem + 2], [3, 0]);
        assert!(!is_ours_to_run(&own));
        own[subsystem] = 2;
        assert!(is_ours_to_run(&own));
    }

    #[test]
    fn anything_else_does_not() {
        for other in [
            with(0, 0x4B50),
            with(PE, 0x454E),
            // 32 bits, ARM, a library, no program at all, and a console.
            with(PE + MACHINE, 0x014C),
            with(PE + MACHINE, 0xAA64),
            with(PE + FLAGS, IS_PROGRAM | IS_LIBRARY),
            with(PE + FLAGS, 0),
            with(PE + KIND, 0x010B),
            with(PE + SUBSYSTEM, 3),
            // The start lies outside what there is.
            with(START_AT + 2, 0xFFFF),
            with(START_AT, 0x01FF),
        ] {
            assert!(!is_ours_to_run(&other));
        }
        for text in [&b""[..], b"MZ", b"<!DOCTYPE html><html>not found</html>"] {
            assert!(!is_ours_to_run(text));
        }
    }

    #[test]
    fn half_a_head_is_no_head() {
        let whole = made_up_head();
        for length in 0..PE + SUBSYSTEM + 2 {
            assert!(!is_ours_to_run(&whole[..length]), "{length}");
        }
        assert!(is_ours_to_run(&whole[..PE + SUBSYSTEM + 2]));
    }
}
