//! Sound devices: the volume and mute of the default output, the mute of
//! the microphone, and the list of outputs with the default one.
//!
//! Everything here is asked of Windows at the moment of the call, and
//! changes arrive as events; nothing is polled. The objects stay on the
//! thread that made them, which must have COM initialised (see
//! [`crate::platform::com::Apartment`]).

use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    eCapture, eCommunications, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{BSTR, Error, GUID, HRESULT, PCWSTR, Result, w};

mod callback;
mod endpoint;
mod watch;

pub use callback::Broken;
pub use endpoint::{Endpoint, VolumeChange, VolumeWatch};
pub use watch::{DeviceEvent, DeviceWatch};

/// `ERROR_NOT_FOUND` as Windows returns it when there is no such device.
const NOT_FOUND: HRESULT = HRESULT(0x8007_0490_u32 as i32);

/// The name of a device as the sound settings show it
/// (`PKEY_Device_FriendlyName`).
const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

/// A device that sound can be played on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputDevice {
    /// Names the device for Windows. Not for showing.
    pub id: String,
    /// The name as the sound settings show it. Empty when Windows does
    /// not give one.
    pub name: String,
    pub is_default: bool,
}

/// The sound devices of this computer.
pub struct Devices {
    enumerator: IMMDeviceEnumerator,
}

impl Devices {
    pub fn open() -> Result<Self> {
        // SAFETY: plain COM activation with valid arguments. Without COM
        // on this thread it fails with an error instead of misbehaving.
        let enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        Ok(Self { enumerator })
    }

    /// The output that plays music and system sounds: the one the volume
    /// keys act on. `None` when the computer has no output.
    pub fn default_output(&self) -> Result<Option<Endpoint>> {
        match self.default_device(eRender, eConsole)? {
            Some(device) => Endpoint::of(&device).map(Some),
            None => Ok(None),
        }
    }

    /// The microphones that apps listen to unless told otherwise: the
    /// default one and the one for calls. Mostly that is one device, and
    /// it is listed once then. Muting them all mutes the user in every
    /// app that did not pick a microphone of its own. Empty when there
    /// is no microphone.
    pub fn default_microphones(&self) -> Result<Vec<Endpoint>> {
        let mut seen = Vec::new();
        let mut microphones = Vec::new();
        for role in [eConsole, eCommunications] {
            let Some(device) = self.default_device(eCapture, role)? else {
                continue;
            };
            let id = device_id(&device)?;
            if !seen.contains(&id) {
                seen.push(id);
                microphones.push(Endpoint::of(&device)?);
            }
        }
        Ok(microphones)
    }

    /// Every output that is plugged in and enabled.
    pub fn outputs(&self) -> Result<Vec<OutputDevice>> {
        let default_id = match self.default_device(eRender, eConsole)? {
            Some(device) => Some(device_id(&device)?),
            None => None,
        };
        // SAFETY: plain COM calls on live objects; the index stays below
        // the count the collection itself reported.
        let devices = unsafe {
            let collection = self
                .enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            (0..collection.GetCount()?)
                .map(|index| collection.Item(index))
                .collect::<Result<Vec<_>>>()?
        };
        devices
            .iter()
            .map(|device| {
                let id = device_id(device)?;
                Ok(OutputDevice {
                    is_default: default_id.as_ref() == Some(&id),
                    name: device_name(device).unwrap_or_default(),
                    id,
                })
            })
            .collect()
    }

    /// Tells `notify` when the default devices or the list of devices
    /// change, for as long as the returned value lives.
    ///
    /// Windows calls `notify` on a thread of its own. It must hand the
    /// event on and return: no waiting, and no dropping of sound objects.
    /// Should it panic, `broken` is set and it is not called again.
    pub fn watch(
        &self,
        broken: &Broken,
        notify: impl Fn(DeviceEvent) + Send + Sync + 'static,
    ) -> Result<DeviceWatch> {
        DeviceWatch::new(&self.enumerator, broken, Box::new(notify))
    }

    fn default_device(&self, flow: EDataFlow, role: ERole) -> Result<Option<IMMDevice>> {
        // SAFETY: plain COM call on a live object.
        match unsafe { self.enumerator.GetDefaultAudioEndpoint(flow, role) } {
            Ok(device) => Ok(Some(device)),
            Err(error) if error.code() == NOT_FOUND => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// Opens the sound page of Windows Settings, where the user picks the
/// output device. Call it only on the user's click: it opens a window.
///
/// Windows has no documented way for an app to change the default output
/// itself. The interface that device switchers use for it is undocumented
/// and has changed between Windows versions, so it is not used here; this
/// page is the documented route.
pub fn open_sound_settings() -> Result<()> {
    // SAFETY: the strings are null-terminated literals, and the call
    // takes no window and no other pointers.
    let outcome = unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            w!("ms-settings:sound"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Not a real handle: a number above 32 means it worked.
    if outcome.0 as usize > 32 {
        Ok(())
    } else {
        Err(Error::new(
            E_FAIL,
            "Windows did not open the sound settings",
        ))
    }
}

fn device_id(device: &IMMDevice) -> Result<String> {
    // SAFETY: GetId hands over a null-terminated string that this code
    // owns. It is read while it is alive and freed exactly once, the way
    // the interface prescribes.
    unsafe {
        let raw = device.GetId()?;
        if raw.is_null() {
            return Ok(String::new());
        }
        let id = String::from_utf16_lossy(raw.as_wide());
        CoTaskMemFree(Some(raw.as_ptr().cast_const().cast()));
        Ok(id)
    }
}

fn device_name(device: &IMMDevice) -> Result<String> {
    // SAFETY: plain COM calls on a live object; the key outlives the call.
    let value = unsafe {
        device
            .OpenPropertyStore(STGM_READ)?
            .GetValue(&FRIENDLY_NAME)?
    };
    Ok(BSTR::try_from(&value)?.to_string())
}
