//! The power state of this PC, and the window messages that say it changed.
//!
//! Nothing here polls. A [`Subscription`] has Windows send
//! [`message::POWER`] to a window, in the app the service window, when the
//! plug, the battery level or battery saver changes. Whoever subscribed to
//! that message passes its first value to [`is_change`] and takes a fresh
//! [`read`] when it matches.
//!
//! [`message::POWER`]: super::service_window::message::POWER

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, HPOWERNOTIFY, RegisterPowerSettingNotification, SYSTEM_POWER_STATUS,
    UnregisterPowerSettingNotification,
};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING, GUID_POWER_SAVING_STATUS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_WINDOW_HANDLE, PBT_APMPOWERSTATUSCHANGE, PBT_POWERSETTINGCHANGE,
};
use windows::core::{GUID, Result};

use crate::system::battery::Reading;

/// The settings whose changes are worth a message: the plug, the battery
/// level and battery saver.
const WATCHED: [GUID; 3] = [
    GUID_ACDC_POWER_SOURCE,
    GUID_BATTERY_PERCENTAGE_REMAINING,
    GUID_POWER_SAVING_STATUS,
];

/// What Windows knows about the battery right now. Cheap: it reads a value
/// Windows already keeps.
pub fn read() -> Result<Reading> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is valid for writes during the call.
    unsafe { GetSystemPowerStatus(&mut status) }?;
    Ok(Reading {
        ac_line: status.ACLineStatus,
        battery_flag: status.BatteryFlag,
        percent: status.BatteryLifePercent,
        status_flag: status.SystemStatusFlag,
        seconds_left: status.BatteryLifeTime,
    })
}

/// Whether a power message says that the power state changed: one of the
/// watched settings, or the charging state, which Windows broadcasts to
/// every top-level window by itself. `kind` is the first value of the
/// message. Its other kinds, such as going to sleep, change nothing here.
pub const fn is_change(kind: usize) -> bool {
    kind == PBT_POWERSETTINGCHANGE as usize || kind == PBT_APMPOWERSTATUSCHANGE as usize
}

/// While this lives, Windows posts a message to the window whenever one of
/// the watched settings changes, and once for each right after
/// registering.
#[derive(Debug)]
pub struct Subscription {
    registrations: Vec<HPOWERNOTIFY>,
}

impl Subscription {
    /// Starts the messages to `window`. When Windows refuses one of the
    /// settings, nothing stays registered.
    pub fn register(window: HWND) -> Result<Self> {
        let mut subscription = Self {
            registrations: Vec::with_capacity(WATCHED.len()),
        };
        for setting in &WATCHED {
            // SAFETY: the setting outlives the call, and the handle is
            // only passed on to Windows. Leaving early drops
            // `subscription`, which undoes what was registered so far.
            let registration = unsafe {
                RegisterPowerSettingNotification(
                    HANDLE(window.0),
                    setting,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                )
            }?;
            subscription.registrations.push(registration);
        }
        Ok(subscription)
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        for registration in self.registrations.drain(..) {
            // SAFETY: the handle came from a successful registration and is
            // released only here. A failure leaves nothing to clean up.
            let _ = unsafe { UnregisterPowerSettingNotification(registration) };
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND};

    use super::*;
    use crate::system::battery::Power;

    #[test]
    fn windows_reports_a_power_state_that_makes_sense() {
        // A PC without a battery is as good an answer as one with.
        let power = Power::from_reading(&read().unwrap());
        if let Some(battery) = power.battery {
            assert!(battery.percent <= 100);
        }
    }

    #[test]
    fn only_power_messages_about_a_change_count() {
        assert!(is_change(PBT_POWERSETTINGCHANGE as usize));
        assert!(is_change(PBT_APMPOWERSTATUSCHANGE as usize));
        assert!(!is_change(PBT_APMSUSPEND as usize));
        assert!(!is_change(PBT_APMRESUMEAUTOMATIC as usize));
        assert!(!is_change(0));
    }
}
