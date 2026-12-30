//! What this process costs right now: memory, handles and processor time.

use std::io;
use std::time::{Duration, Instant};

use windows::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetCurrentThread, GetGuiResources,
    GetProcessHandleCount,
};
use windows::Win32::System::WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime};

/// How often and how long [`cycles_per_second`] runs flat out.
const CALIBRATION_TRIES: u32 = 5;
const CALIBRATION_RUN: Duration = Duration::from_millis(10);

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
    /// Cycles of the processor used since the process started, on all its
    /// threads. Windows counts these exactly, where the times it keeps are
    /// only sampled at every tick of its clock and miss a run that fits
    /// between two ticks. [`cycles_per_second`] tells how much time they
    /// stand for.
    pub cycles: u64,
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
        // SAFETY: both calls only read counters of this process.
        let (gdi_objects, user_objects) = unsafe {
            (
                GetGuiResources(process, GR_GDIOBJECTS),
                GetGuiResources(process, GR_USEROBJECTS),
            )
        };
        let mut cycles = 0;
        // SAFETY: `cycles` is valid for the write.
        unsafe { QueryProcessCycleTime(process, &mut cycles) }?;
        Ok(Self {
            private_bytes: memory.PrivateUsage as u64,
            handles,
            gdi_objects,
            user_objects,
            cycles,
        })
    }

    /// The processor time used between an earlier reading and this one, on
    /// a PC that does `rate` cycles a second.
    pub fn time_since(&self, earlier: &Self, rate: f64) -> Duration {
        let cycles = self.cycles.saturating_sub(earlier.cycles);
        Duration::try_from_secs_f64(cycles as f64 / rate).unwrap_or(Duration::ZERO)
    }
}

/// How many cycles one second of running takes on this PC, found by
/// running flat out for a moment. The best of a few tries counts: being
/// interrupted can only make a try look slower.
pub fn cycles_per_second() -> io::Result<f64> {
    let mut best = 0.0_f64;
    for _ in 0..CALIBRATION_TRIES {
        let cycles = thread_cycles()?;
        let start = Instant::now();
        while start.elapsed() < CALIBRATION_RUN {
            std::hint::spin_loop();
        }
        let seconds = start.elapsed().as_secs_f64();
        best = best.max(thread_cycles()?.saturating_sub(cycles) as f64 / seconds);
    }
    if best > 0.0 {
        Ok(best)
    } else {
        Err(io::Error::other("the processor counted no cycles"))
    }
}

/// The cycles the calling thread has run for.
fn thread_cycles() -> io::Result<u64> {
    let mut cycles = 0;
    // SAFETY: the handle always means the calling thread and needs no
    // closing, and `cycles` is valid for the write.
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) }?;
    Ok(cycles)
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
    fn cycles_turn_into_the_time_that_was_worked() {
        let rate = cycles_per_second().unwrap();
        // Any processor this runs on does between 10 MHz and 100 GHz, also
        // when the PC is so busy that the try was interrupted a lot.
        assert!((1e7..1e11).contains(&rate), "{rate}");
        let before = Usage::now().unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(30) {
            std::hint::spin_loop();
        }
        let worked = Usage::now().unwrap().time_since(&before, rate);
        assert!(worked > Duration::ZERO);
        assert_eq!(before.time_since(&before, rate), Duration::ZERO);
    }
}
