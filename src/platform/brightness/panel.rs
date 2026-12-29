//! The built-in panel of a laptop, through the brightness requests of its
//! driver.

use std::fs::{File, OpenOptions};
use std::os::windows::io::AsRawHandle;

use windows::Win32::Devices::Display::{
    DISPLAYPOLICY_AC, DISPLAYPOLICY_DC, IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
    IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS, IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::IO::DeviceIoControl;

use crate::platform::power;
use crate::system::brightness::{Levels, PanelPolicy, Percent, Refusal, panel_level};

/// The name under which Windows offers the panel's driver.
const DEVICE: &str = r"\\.\LCD";
/// Room for the list of supported levels: one byte each, and a driver
/// lists at most the 101 whole percentages.
const LEVELS_ROOM: usize = 256;
/// A brightness state as the driver exchanges it (`DISPLAY_BRIGHTNESS`):
/// the power source it is about, the level on mains, the level on battery.
const STATE_BYTES: usize = 3;

pub(super) struct Panel {
    device: File,
    levels: Levels,
    level: Result<Percent, Refusal>,
}

impl Panel {
    /// `None` on a PC without a built-in panel, and for a panel whose
    /// driver lists no levels to choose from.
    pub(super) fn open() -> Option<Self> {
        // The requests ask for no particular access, so a read-only handle
        // does where a writable one is refused.
        let device = OpenOptions::new()
            .read(true)
            .write(true)
            .open(DEVICE)
            .or_else(|_| File::open(DEVICE))
            .ok()?;
        let mut reported = [0_u8; LEVELS_ROOM];
        let count = control(
            &device,
            IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS,
            &[],
            &mut reported,
        )?;
        let levels = Levels::new(reported.get(..count)?)?;
        let level = read(&device).ok_or(Refusal::NotSupported);
        Some(Self {
            device,
            levels,
            level,
        })
    }

    pub(super) fn level(&self) -> Result<Percent, Refusal> {
        self.level
    }

    pub(super) fn refresh(&mut self) {
        // A panel that is silent for a moment keeps what it last said.
        if let Some(level) = read(&self.device) {
            self.level = Ok(level);
        }
    }

    pub(super) fn set(&mut self, wanted: Percent) -> Result<Percent, Refusal> {
        let level = self.levels.nearest(wanted);
        // One level for both power sources, as Windows itself keeps it:
        // the screen does not jump when the plug goes in or out.
        let both = (DISPLAYPOLICY_AC | DISPLAYPOLICY_DC) as u8;
        let state = [both, level.get(), level.get()];
        control(
            &self.device,
            IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            &state,
            &mut [],
        )
        .ok_or(Refusal::Failed)?;
        self.level = Ok(level);
        Ok(level)
    }
}

/// The level the panel is at now.
fn read(device: &File) -> Option<Percent> {
    let mut state = [0_u8; STATE_BYTES];
    let written = control(
        device,
        IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
        &[],
        &mut state,
    )?;
    if written < STATE_BYTES {
        return None;
    }
    let [policy, on_mains, on_battery] = state;
    let policy = match u32::from(policy) {
        DISPLAYPOLICY_AC => PanelPolicy::Mains,
        DISPLAYPOLICY_DC => PanelPolicy::Battery,
        _ => PanelPolicy::Unclear,
    };
    // Not knowing the plug counts as plugged in, as on a desktop PC.
    let plugged_in = power::read().map_or(true, |reading| reading.ac_line != 0);
    let level = panel_level(policy, on_mains, on_battery, plugged_in);
    Some(Percent::new(level.into()))
}

/// Sends one request to the driver and waits for it. Returns how many
/// bytes of `output` the driver filled, or `None` when it refused.
fn control(device: &File, request: u32, input: &[u8], output: &mut [u8]) -> Option<usize> {
    let mut filled = 0_u32;
    // SAFETY: the handle is open for as long as `device` lives. Each
    // buffer is valid for the length passed along with it, or left out
    // when empty, and the call returns before they go away: the handle
    // was not opened for overlapped use.
    unsafe {
        DeviceIoControl(
            HANDLE(device.as_raw_handle()),
            request,
            (!input.is_empty()).then_some(input.as_ptr().cast()),
            input.len() as u32,
            (!output.is_empty()).then_some(output.as_mut_ptr().cast()),
            output.len() as u32,
            Some(&mut filled),
            None,
        )
    }
    .ok()?;
    Some(filled as usize)
}
