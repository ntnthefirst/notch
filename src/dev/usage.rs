//! What this process costs right now: memory, handles and processor time.

use std::io;
use std::time::Duration;

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources, GetProcessHandleCount,
    GetProcessTimes,
};

/// One reading of the meters of this process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// Memory that belongs to this process alone, in bytes.
    pub private_bytes: u64,
    /// Open handles to files, events and other kernel objects.
    pub handles: u32,
    /// Bitmaps, device contexts and other drawing objects.
    pub gdi_objects: u32,
    /// Windows, cursors and other objects of the desktop.
    pub user_objects: u32,
    /// Processor time used since the process started, on all its threads.
    pub cpu: Duration,
}

impl Usage {
    /// Reads the meters.
    pub fn now() -> io::Result<Self> {
        // SAFETY: the call returns a handle that always means this process
        // and needs no closing.
        let process = unsafe { GetCurrentProcess() };
        let mut memory = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        // SAFETY: `memory` is valid for a write of the size passed, which is
        // its own. The longer form of the structure starts with the short
        // one, and its size tells Windows which of the two it is given.
        let read = unsafe {
            K32GetProcessMemoryInfo(
                process,
                (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(),
                memory.cb,
            )
        };
        if !read.as_bool() {
            return Err(io::Error::last_os_error());
        }
        let mut handles = 0;
        // SAFETY: `handles` is valid for the write.
        unsafe { GetProcessHandleCount(process, &mut handles) }?;
        let (mut created, mut exited) = (FILETIME::default(), FILETIME::default());
        let (mut kernel, mut user) = (FILETIME::default(), FILETIME::default());
        // SAFETY: all four are valid for the write.
        unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) }?;
        // SAFETY: both calls only read counters of this process.
        let (gdi_objects, user_objects) = unsafe {
            (
                GetGuiResources(process, GR_GDIOBJECTS),
                GetGuiResources(process, GR_USEROBJECTS),
            )
        };
        Ok(Self {
            private_bytes: memory.PrivateUsage as u64,
            handles,
            gdi_objects,
            user_objects,
            cpu: duration(kernel) + duration(user),
        })
    }
}

/// A span of time as Windows counts it: in steps of 100 nanoseconds.
fn duration(time: FILETIME) -> Duration {
    let steps = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    Duration::from_nanos(steps.saturating_mul(100))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_meters_read_something_believable() {
        let usage = Usage::now().unwrap();
        assert!(usage.private_bytes > 100_000);
        assert!(usage.handles > 0);
    }

    #[test]
    fn processor_time_only_grows() {
        let before = Usage::now().unwrap();
        let mut sum = 0u64;
        for step in 0..2_000_000u64 {
            sum = sum.wrapping_add(std::hint::black_box(step));
        }
        assert!(sum > 0);
        assert!(Usage::now().unwrap().cpu >= before.cpu);
    }

    #[test]
    fn windows_counts_time_in_hundreds_of_nanoseconds() {
        let time = FILETIME {
            dwLowDateTime: 10_000_000,
            dwHighDateTime: 0,
        };
        assert_eq!(duration(time), Duration::from_secs(1));
        let long = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 1,
        };
        assert_eq!(duration(long), Duration::from_nanos((1u64 << 32) * 100));
    }
}
