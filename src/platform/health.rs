//! How busy the computer is: processor time and memory.
//!
//! Two read-only questions to Windows. They change nothing and need no
//! rights, so they are safe to ask as often as a widget refreshes.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

use crate::widgets::local::system::{CpuTimes, Memory};

/// Processor time since Windows started, added up over all processors.
/// Nothing when Windows will not say.
pub fn cpu_times() -> Option<CpuTimes> {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: the three pointers are to locals that are valid for writes
    // for the length of the call.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    // Kernel time includes the idle time.
    Some(CpuTimes {
        idle: ticks(idle),
        total: ticks(kernel).saturating_add(ticks(user)),
    })
}

/// How much memory the computer has and how much of it is free.
pub fn memory() -> Option<Memory> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is valid for writes and `dwLength` holds its size,
    // which is how the call knows how much it may write.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    Some(Memory {
        total_bytes: status.ullTotalPhys,
        free_bytes: status.ullAvailPhys.min(status.ullTotalPhys),
    })
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processor_time_is_one_number_of_64_bits() {
        let time = FILETIME {
            dwLowDateTime: 0x89ab_cdef,
            dwHighDateTime: 0x0123_4567,
        };
        assert_eq!(ticks(time), 0x0123_4567_89ab_cdef);
        assert_eq!(ticks(FILETIME::default()), 0);
    }
}
