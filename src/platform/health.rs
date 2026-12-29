//! How busy the computer is: processor time, memory and the battery.
//!
//! Three read-only questions to Windows. They change nothing and need no
//! rights, so they are safe to ask as often as a widget refreshes.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

use crate::widgets::local::system::{Battery, CpuMeter, CpuTimes, Health, Memory};

/// `ACLineStatus` when the computer runs on mains power.
const AC_ONLINE: u8 = 1;
/// The bit of `BatteryFlag` that says the battery is charging.
const FLAG_CHARGING: u8 = 8;
/// The bit of `BatteryFlag` that says there is no battery.
const FLAG_NO_BATTERY: u8 = 128;
/// What Windows fills in when it does not know a value.
const UNKNOWN: u8 = 255;

/// One look at the computer. `meter` remembers the reading before, which
/// the processor load is measured against, so the first look has no load.
pub fn read(meter: &mut CpuMeter) -> Health {
    Health {
        cpu_percent: cpu_times().and_then(|times| meter.load(times)),
        memory: memory(),
        battery: battery(),
    }
}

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

/// The battery, or nothing on a computer without one.
pub fn battery() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a local that is valid for writes for the length
    // of the call.
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    battery_from(
        status.ACLineStatus,
        status.BatteryFlag,
        status.BatteryLifePercent,
    )
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// Makes sense of the three bytes Windows gives about the battery.
fn battery_from(ac_line: u8, flag: u8, percent: u8) -> Option<Battery> {
    if flag == UNKNOWN || flag & FLAG_NO_BATTERY != 0 || percent > 100 {
        return None;
    }
    Some(Battery {
        percent,
        plugged_in: ac_line == AC_ONLINE,
        charging: flag & FLAG_CHARGING != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_answers_the_questions() {
        let first = cpu_times().unwrap();
        assert!(first.idle <= first.total);
        let second = cpu_times().unwrap();
        assert!(second.total >= first.total);

        let memory = memory().unwrap();
        assert!(memory.total_bytes > 0);
        assert!(memory.free_bytes <= memory.total_bytes);

        // A desktop has no battery; a laptop has one with a sane level.
        assert!(battery().is_none_or(|battery| battery.percent <= 100));
    }

    #[test]
    fn one_look_gathers_what_is_known() {
        let mut meter = CpuMeter::new();
        let first = read(&mut meter);
        assert_eq!(first.cpu_percent, None);
        assert!(first.memory.is_some());
        // Two looks right after each other may see no time pass.
        let second = read(&mut meter);
        assert!(
            second
                .cpu_percent
                .is_none_or(|load| (0.0..=100.0).contains(&load))
        );
    }

    #[test]
    fn processor_time_is_one_number_of_64_bits() {
        let time = FILETIME {
            dwLowDateTime: 0x89ab_cdef,
            dwHighDateTime: 0x0123_4567,
        };
        assert_eq!(ticks(time), 0x0123_4567_89ab_cdef);
        assert_eq!(ticks(FILETIME::default()), 0);
    }

    #[test]
    fn the_battery_bytes_are_read_as_windows_documents_them() {
        assert_eq!(
            battery_from(1, 8, 80),
            Some(Battery {
                percent: 80,
                plugged_in: true,
                charging: true
            })
        );
        assert_eq!(
            battery_from(0, 1, 100),
            Some(Battery {
                percent: 100,
                plugged_in: false,
                charging: false
            })
        );
        // Mains unknown counts as not plugged in.
        assert_eq!(battery_from(255, 2, 30).map(|b| b.plugged_in), Some(false));
        assert_eq!(battery_from(0, 4 | 8, 3).map(|b| b.charging), Some(true));
    }

    #[test]
    fn no_battery_or_no_answer_gives_nothing() {
        assert_eq!(battery_from(1, 128, 255), None);
        assert_eq!(battery_from(1, 128, 50), None);
        assert_eq!(battery_from(1, 255, 50), None);
        assert_eq!(battery_from(1, 0, 255), None);
        assert_eq!(battery_from(1, 0, 101), None);
    }
}
