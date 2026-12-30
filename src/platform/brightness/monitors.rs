//! Plugged-in monitors, through the physical monitor functions (DDC/CI).

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY, DestroyPhysicalMonitor, DisplayConfigGetDeviceInfo,
    GetDisplayConfigBufferSizes, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    SetMonitorBrightness,
};
use windows::Win32::Foundation::{
    BOOL, ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HANDLE, LPARAM, RECT, TRUE,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};

use crate::platform::wide::until_null;
use crate::system::brightness::{Found, Output, Percent, Range, Refusal, Role, roles};

/// The display configuration can change between asking its size and
/// fetching it.
const ATTEMPTS: usize = 3;

/// A handle to one physical monitor, released when dropped.
struct Handle(HANDLE);

// SAFETY: a physical monitor handle belongs to the process, not to the
// thread that opened it, and the functions that take one may be called
// from any thread.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from GetPhysicalMonitorsFromHMONITOR and
        // is released only here. A failure leaves nothing to clean up.
        let _ = unsafe { DestroyPhysicalMonitor(self.0) };
    }
}

impl Handle {
    /// Asks the monitor for its brightness and the values it takes.
    /// `None` when it does not answer, which is how a monitor without
    /// DDC/CI shows.
    fn ask(&self) -> Option<(Range, u32)> {
        let (mut min, mut now, mut max) = (0_u32, 0_u32, 0_u32);
        // SAFETY: the handle is open, and the three numbers are valid for
        // writes during the call.
        let answered = unsafe { GetMonitorBrightness(self.0, &mut min, &mut now, &mut max) } != 0;
        answered
            .then(|| Range::new(min, max))
            .flatten()
            .map(|range| (range, now))
    }
}

/// A plugged-in monitor.
pub(super) struct Monitor {
    handle: Handle,
    name: String,
    /// The values it takes, or `None` when it cannot be dimmed from here.
    range: Option<Range>,
    level: Result<Percent, Refusal>,
}

impl Monitor {
    fn new(handle: Handle, name: String, answer: Option<(Range, u32)>) -> Self {
        Self {
            handle,
            name,
            range: answer.map(|(range, _)| range),
            level: answer
                .map(|(range, now)| range.percent(now))
                .ok_or(Refusal::NotSupported),
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn level(&self) -> Result<Percent, Refusal> {
        self.level
    }

    pub(super) fn refresh(&mut self) {
        // A monitor that is asleep keeps what it last said.
        if let Some((range, now)) = self.range.and_then(|_| self.handle.ask()) {
            self.range = Some(range);
            self.level = Ok(range.percent(now));
        }
    }

    pub(super) fn set(&mut self, wanted: Percent) -> Result<Percent, Refusal> {
        let range = self.range.ok_or(Refusal::NotSupported)?;
        let value = range.raw(wanted);
        // SAFETY: the handle is open for as long as `self` lives.
        let taken = unsafe { SetMonitorBrightness(self.handle.0, value) } != 0;
        if !taken {
            return Err(Refusal::Failed);
        }
        let level = range.percent(value);
        self.level = Ok(level);
        Ok(level)
    }
}

/// Finds the physical monitors, asks each for its brightness and sorts
/// out which of them is the PC's own panel. Returns the role of every
/// monitor found, and the plugged-in ones ready for use.
pub(super) fn find() -> (Vec<Role>, Vec<Monitor>) {
    let physical = physical_monitors();
    let answers: Vec<_> = physical.iter().map(|(handle, _)| handle.ask()).collect();
    let found: Vec<Found> = physical
        .iter()
        .zip(&answers)
        .map(|((_, source), answer)| Found {
            source: source.clone(),
            answers: answer.is_some(),
        })
        .collect();
    let roles = roles(&outputs(), &found);
    let monitors = physical
        .into_iter()
        .zip(answers)
        .zip(&roles)
        .filter_map(|(((handle, _), answer), role)| match role {
            // Its handle is of no use here and is released on the spot.
            Role::BuiltIn => None,
            Role::External(name) => Some(Monitor::new(handle, name.clone(), answer)),
        })
        .collect();
    (roles, monitors)
}

/// Every physical monitor with the desktop area it shows.
fn physical_monitors() -> Vec<(Handle, String)> {
    let mut areas: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback receives the address of `areas` and is only
    // called before EnumDisplayMonitors returns, while `areas` is alive
    // and not otherwise in use. No device context and no clip rectangle
    // means every area of the desktop.
    let _ = unsafe {
        EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(collect_area),
            LPARAM(&raw mut areas as isize),
        )
    };
    let mut physical = Vec::new();
    for area in areas {
        let source = area_name(area);
        let mut count = 0_u32;
        // SAFETY: `count` is valid for a write.
        let counted = unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(area, &mut count) };
        if counted.is_err() || count == 0 {
            continue;
        }
        let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
        // SAFETY: the list has room for exactly the count that was asked.
        if unsafe { GetPhysicalMonitorsFromHMONITOR(area, &mut list) }.is_err() {
            continue;
        }
        // Each handle gets its owner at once, so none can be forgotten.
        physical.extend(
            list.iter()
                .map(|monitor| (Handle(monitor.hPhysicalMonitor), source.clone())),
        );
    }
    physical
}

unsafe extern "system" fn collect_area(
    area: HMONITOR,
    _context: HDC,
    _bounds: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: `data` is the address of the list in `physical_monitors`,
    // which is alive and only reached through this pointer during the
    // enumeration.
    let areas = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    areas.push(area);
    TRUE
}

/// The Windows name of a desktop area, such as `\\.\DISPLAY1`.
fn area_name(area: HMONITOR) -> String {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: the pointer covers the whole extended structure, which says
    // so in its size field; the call writes no more than that.
    let known = unsafe { GetMonitorInfoW(area, (&raw mut info).cast::<MONITORINFO>()) };
    if known.as_bool() {
        until_null(&info.szDevice)
    } else {
        String::new()
    }
}

/// The outputs that show a picture now. Empty when Windows will not say;
/// every monitor then counts as plugged in and nameless.
fn outputs() -> Vec<Output> {
    active_paths()
        .unwrap_or_default()
        .iter()
        .filter_map(output_of)
        .collect()
}

fn active_paths() -> Option<Vec<DISPLAYCONFIG_PATH_INFO>> {
    for _ in 0..ATTEMPTS {
        let (mut path_count, mut mode_count) = (0_u32, 0_u32);
        // SAFETY: both counters are valid for writes.
        let sized = unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
        };
        if sized != ERROR_SUCCESS {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        // SAFETY: each array holds as many elements as its counter says,
        // and arrays and counters are valid for writes during the call.
        let filled = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        match filled {
            ERROR_SUCCESS => {
                paths.truncate(path_count as usize);
                return Some(paths);
            }
            // A monitor was plugged in between the two calls.
            ERROR_INSUFFICIENT_BUFFER => {}
            _ => return None,
        }
    }
    None
}

fn output_of(path: &DISPLAYCONFIG_PATH_INFO) -> Option<Output> {
    let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        },
        ..Default::default()
    };
    // SAFETY: the pointer covers the whole structure, whose header states
    // its kind and size; the call writes no more than that.
    let named = unsafe { DisplayConfigGetDeviceInfo((&raw mut source).cast()) };
    if named != 0 {
        return None;
    }
    let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
        },
        ..Default::default()
    };
    // SAFETY: as above, for the other structure.
    let named = unsafe { DisplayConfigGetDeviceInfo((&raw mut target).cast()) };
    // A monitor that will not give its name is still an output.
    let name = if named == 0 {
        until_null(&target.monitorFriendlyDeviceName)
    } else {
        String::new()
    };
    Some(Output {
        source: until_null(&source.viewGdiDeviceName),
        name,
        built_in: is_built_in(path.targetInfo.outputTechnology),
    })
}

/// Whether a connector is one that only exists inside a PC.
fn is_built_in(technology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> bool {
    [
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
    ]
    .contains(&technology)
}
