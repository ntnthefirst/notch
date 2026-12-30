//! Ending this process without a farewell to its libraries.
//!
//! When a process ends the ordinary way, Windows first stops all threads
//! but one and then lets every library clean up. The driver of a
//! graphics card may be waiting for one of those threads. A process that
//! had drawn a page of a PDF, and had also drawn with Direct2D or
//! converted sound or video, was seen to crash or to hang there after its
//! work was done, inside a driver of AMD. The panel draws with Direct2D,
//! so one PDF is enough. The app is therefore ended by Windows instead,
//! after it has let go of everything by itself.

use std::io::Write;

use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

/// Ends this process now, with this exit code. Nothing runs after it, so
/// whatever must be saved or released is so already.
pub fn leave(code: u8) -> ! {
    // What was printed without a line end is still held back.
    let _ = std::io::stdout().flush();
    // SAFETY: the handle always means this process, which may end itself.
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), u32::from(code)) };
    // Never reached, unless Windows refused.
    std::process::exit(i32::from(code))
}
