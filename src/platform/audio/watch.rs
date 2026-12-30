//! Tells the owner when sound devices come, go or change roles.

use std::ffi::c_void;

use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Vtbl, eCapture, eCommunications, eConsole, eRender,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::core::{HRESULT, PCWSTR, Result};

use super::FRIENDLY_NAME;
use super::callback::{Broken, Callback, at_the_border};

/// What changed among the sound devices. It names no device: read the
/// list or the default again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceEvent {
    /// Another output plays music and system sounds now, or none does.
    /// An [`super::Endpoint`] asked for earlier still belongs to the old
    /// one.
    DefaultOutput,
    /// Another microphone is the default one or the one for calls now,
    /// or none is.
    DefaultMicrophone,
    /// A device was added, removed, plugged in, unplugged or renamed.
    Devices,
}

/// Keeps a device watcher registered. Dropping it takes the watcher off.
pub struct DeviceWatch {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
}

impl DeviceWatch {
    pub(super) fn new(
        enumerator: &IMMDeviceEnumerator,
        broken: &Broken,
        notify: Notify,
    ) -> Result<Self> {
        let client = notification_client(notify, Broken::clone(broken));
        // SAFETY: plain COM call on a live object. The client is taken
        // off again when the watch is dropped.
        unsafe { enumerator.RegisterEndpointNotificationCallback(&client)? };
        Ok(Self {
            enumerator: enumerator.clone(),
            client,
        })
    }
}

impl Drop for DeviceWatch {
    fn drop(&mut self) {
        // SAFETY: plain COM call on a live object, with the client that
        // was registered on it.
        // Nothing useful can be done if Windows refuses.
        let _ = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.client)
        };
    }
}

pub(super) type Notify = Box<dyn Fn(DeviceEvent) + Send + Sync>;
type Client = Callback<IMMNotificationClient_Vtbl, (Notify, Broken)>;

static VTABLE: IMMNotificationClient_Vtbl = IMMNotificationClient_Vtbl {
    base__: Client::UNKNOWN,
    OnDeviceStateChanged: on_state_changed,
    OnDeviceAdded: on_added_or_removed,
    OnDeviceRemoved: on_added_or_removed,
    OnDefaultDeviceChanged: on_default_changed,
    OnPropertyValueChanged: on_property_changed,
};

fn notification_client(notify: Notify, broken: Broken) -> IMMNotificationClient {
    Client::create(&VTABLE, (notify, broken))
}

/// Passes an event to the owner of the client behind `this`.
///
/// # Safety
/// `this` must be the pointer a method in [`VTABLE`] was called with.
unsafe fn tell(this: *mut c_void, event: DeviceEvent) -> HRESULT {
    // SAFETY: by the contract above, `this` is a live client made by
    // `notification_client`.
    let (notify, broken) = unsafe { Client::state(this) };
    at_the_border(broken, || notify(event))
}

unsafe extern "system" fn on_state_changed(
    this: *mut c_void,
    _device: PCWSTR,
    _state: DEVICE_STATE,
) -> HRESULT {
    // SAFETY: Windows calls this through the client's own vtable.
    unsafe { tell(this, DeviceEvent::Devices) }
}

unsafe extern "system" fn on_added_or_removed(this: *mut c_void, _device: PCWSTR) -> HRESULT {
    // SAFETY: Windows calls this through the client's own vtable.
    unsafe { tell(this, DeviceEvent::Devices) }
}

unsafe extern "system" fn on_default_changed(
    this: *mut c_void,
    flow: EDataFlow,
    role: ERole,
    _device: PCWSTR,
) -> HRESULT {
    match default_changed(flow, role) {
        // SAFETY: Windows calls this through the client's own vtable.
        Some(event) => unsafe { tell(this, event) },
        None => S_OK,
    }
}

unsafe extern "system" fn on_property_changed(
    this: *mut c_void,
    _device: PCWSTR,
    key: PROPERTYKEY,
) -> HRESULT {
    // Devices change many properties all the time. Only the name is
    // shown.
    if is_name(&key) {
        // SAFETY: Windows calls this through the client's own vtable.
        unsafe { tell(this, DeviceEvent::Devices) }
    } else {
        S_OK
    }
}

/// Windows reports a new default once for every role a device plays.
/// Only the roles that are read here count.
fn default_changed(flow: EDataFlow, role: ERole) -> Option<DeviceEvent> {
    if flow == eRender && role == eConsole {
        Some(DeviceEvent::DefaultOutput)
    } else if flow == eCapture && (role == eConsole || role == eCommunications) {
        Some(DeviceEvent::DefaultMicrophone)
    } else {
        None
    }
}

fn is_name(key: &PROPERTYKEY) -> bool {
    key.fmtid == FRIENDLY_NAME.fmtid && key.pid == FRIENDLY_NAME.pid
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::sync::mpsc;

    use windows::Win32::Media::Audio::{DEVICE_STATE_ACTIVE, eMultimedia};
    use windows::core::{GUID, w};

    use super::*;

    #[test]
    fn only_the_roles_that_are_read_count_as_a_new_default() {
        assert_eq!(
            default_changed(eRender, eConsole),
            Some(DeviceEvent::DefaultOutput)
        );
        assert_eq!(
            default_changed(eCapture, eCommunications),
            Some(DeviceEvent::DefaultMicrophone)
        );
        assert_eq!(
            default_changed(eCapture, eConsole),
            Some(DeviceEvent::DefaultMicrophone)
        );
        assert_eq!(default_changed(eRender, eMultimedia), None);
        assert_eq!(default_changed(eRender, eCommunications), None);
        assert_eq!(default_changed(eCapture, eMultimedia), None);
    }

    #[test]
    fn the_client_passes_on_what_windows_reports() {
        let (sender, events) = mpsc::channel();
        let notify = Box::new(move |event| {
            let _ = sender.send(event);
        });
        let client = notification_client(notify, Broken::default());
        let device = w!("a device");
        let other_key = PROPERTYKEY {
            fmtid: GUID::from_u128(7),
            pid: FRIENDLY_NAME.pid,
        };
        // SAFETY: the client is called the way Windows calls it, with
        // strings and keys that live through each call.
        unsafe {
            client
                .OnDefaultDeviceChanged(eRender, eConsole, device)
                .unwrap();
            client
                .OnDefaultDeviceChanged(eRender, eMultimedia, device)
                .unwrap();
            client
                .OnDefaultDeviceChanged(eCapture, eCommunications, device)
                .unwrap();
            client.OnDeviceAdded(device).unwrap();
            client.OnDeviceRemoved(device).unwrap();
            client
                .OnDeviceStateChanged(device, DEVICE_STATE_ACTIVE)
                .unwrap();
            client.OnPropertyValueChanged(device, other_key).unwrap();
            client
                .OnPropertyValueChanged(device, FRIENDLY_NAME)
                .unwrap();
        }
        drop(client);
        let seen: Vec<_> = events.iter().collect();
        assert_eq!(
            seen,
            [
                DeviceEvent::DefaultOutput,
                DeviceEvent::DefaultMicrophone,
                DeviceEvent::Devices,
                DeviceEvent::Devices,
                DeviceEvent::Devices,
                DeviceEvent::Devices,
            ]
        );
    }

    #[test]
    fn a_panic_of_the_one_who_is_told_stays_on_this_side() {
        let broken = Broken::default();
        let notify = Box::new(|_| panic!("a fault in the app"));
        let client = notification_client(notify, Broken::clone(&broken));
        // SAFETY: called the way Windows calls it, with a string that
        // lives through the call.
        let answer = unsafe { client.OnDeviceAdded(w!("a device")) };
        assert!(answer.is_err());
        assert!(broken.load(Ordering::Relaxed));
    }
}
