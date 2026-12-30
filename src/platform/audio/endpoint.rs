//! The volume and mute of one sound device.

use std::ffi::c_void;

use windows::Win32::Foundation::{BOOL, E_INVALIDARG, S_OK};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Vtbl,
};
use windows::Win32::Media::Audio::{AUDIO_VOLUME_NOTIFICATION_DATA, IMMDevice};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{Error, GUID, HRESULT, Result};

use super::callback::{Broken, Callback, at_the_border};

/// Marks the changes this app makes, so a watcher can tell them from the
/// ones made elsewhere: the volume keys, the taskbar, another app.
const OWN_CHANGE: GUID = GUID::from_u128(0x6f2d7c41_9b0e_4a53_8e17_c2a4d85b9f36);

/// The volume and mute of a device after a change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumeChange {
    /// From silent, 0, to full, 1.
    pub volume: f32,
    pub muted: bool,
    /// Whether this app made the change itself. What it shows is then
    /// already right.
    pub own: bool,
}

/// The volume and mute of one device, as the volume keys change them.
///
/// It belongs to the device that was the default when it was asked for.
/// When the default changes, ask for a new one.
pub struct Endpoint {
    volume: IAudioEndpointVolume,
}

impl Endpoint {
    pub(super) fn of(device: &IMMDevice) -> Result<Self> {
        // SAFETY: plain COM activation on a live device, with no
        // activation parameters.
        let volume = unsafe { device.Activate(CLSCTX_ALL, None)? };
        Ok(Self { volume })
    }

    /// From silent, 0, to full, 1, on the scale of the volume slider.
    pub fn volume(&self) -> Result<f32> {
        // SAFETY: plain COM call on a live object.
        let volume = unsafe { self.volume.GetMasterVolumeLevelScalar()? };
        Ok(volume.clamp(0.0, 1.0))
    }

    /// Sets the volume, from silent, 0, to full, 1. Leaves mute alone.
    pub fn set_volume(&self, volume: f32) -> Result<()> {
        let volume = settable(volume)?;
        // SAFETY: plain COM call on a live object; the context it points
        // to is a constant.
        unsafe { self.volume.SetMasterVolumeLevelScalar(volume, &OWN_CHANGE) }
    }

    pub fn is_muted(&self) -> Result<bool> {
        // SAFETY: plain COM call on a live object.
        Ok(unsafe { self.volume.GetMute()? }.as_bool())
    }

    pub fn set_muted(&self, muted: bool) -> Result<()> {
        // SAFETY: plain COM call on a live object; the context it points
        // to is a constant.
        unsafe { self.volume.SetMute(BOOL::from(muted), &OWN_CHANGE) }
    }

    /// Tells `notify` about every change of volume or mute on this
    /// device, for as long as the returned value lives.
    ///
    /// Windows calls `notify` on a thread of its own. It must hand the
    /// change on and return: no waiting, and no dropping of sound objects.
    /// Should it panic, `broken` is set and it is not called again.
    pub fn watch(
        &self,
        broken: &Broken,
        notify: impl Fn(VolumeChange) + Send + Sync + 'static,
    ) -> Result<VolumeWatch> {
        let callback = volume_callback(Box::new(notify), Broken::clone(broken));
        // SAFETY: plain COM call on a live object. The callback is taken
        // off again when the watch is dropped.
        unsafe { self.volume.RegisterControlChangeNotify(&callback)? };
        Ok(VolumeWatch {
            volume: self.volume.clone(),
            callback,
        })
    }
}

/// Keeps a volume watcher registered. Dropping it takes the watcher off.
pub struct VolumeWatch {
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Drop for VolumeWatch {
    fn drop(&mut self) {
        // SAFETY: plain COM call on a live object, with the callback that
        // was registered on it.
        // A device that was unplugged refuses; nothing is left on it then.
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.callback) };
    }
}

type Notify = Box<dyn Fn(VolumeChange) + Send + Sync>;
type VolumeCallback = Callback<IAudioEndpointVolumeCallback_Vtbl, (Notify, Broken)>;

static VTABLE: IAudioEndpointVolumeCallback_Vtbl = IAudioEndpointVolumeCallback_Vtbl {
    base__: VolumeCallback::UNKNOWN,
    OnNotify: on_notify,
};

fn volume_callback(notify: Notify, broken: Broken) -> IAudioEndpointVolumeCallback {
    VolumeCallback::create(&VTABLE, (notify, broken))
}

unsafe extern "system" fn on_notify(
    this: *mut c_void,
    data: *mut AUDIO_VOLUME_NOTIFICATION_DATA,
) -> HRESULT {
    // SAFETY: Windows passes a record that stays valid for this call; a
    // null pointer is left alone. The record is copied out, as nothing
    // may be kept of it afterwards.
    let Some(data) = (unsafe { data.as_ref() }).copied() else {
        return S_OK;
    };
    // SAFETY: Windows calls this through the vtable of a callback made
    // above, with that callback's own pointer.
    let (notify, broken) = unsafe { VolumeCallback::state(this) };
    at_the_border(broken, || notify(change(&data)))
}

/// A volume the device can be set to. What is not a number is refused
/// rather than guessed at: a wrong guess is heard at once.
fn settable(volume: f32) -> Result<f32> {
    if volume.is_finite() {
        Ok(volume.clamp(0.0, 1.0))
    } else {
        Err(Error::from(E_INVALIDARG))
    }
}

fn change(data: &AUDIO_VOLUME_NOTIFICATION_DATA) -> VolumeChange {
    let volume = data.fMasterVolume;
    VolumeChange {
        volume: if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.0
        },
        muted: data.bMuted.as_bool(),
        own: data.guidEventContext == OWN_CHANGE,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::sync::mpsc;

    use super::*;

    fn record(volume: f32, muted: bool, context: GUID) -> AUDIO_VOLUME_NOTIFICATION_DATA {
        AUDIO_VOLUME_NOTIFICATION_DATA {
            guidEventContext: context,
            bMuted: BOOL::from(muted),
            fMasterVolume: volume,
            nChannels: 1,
            afChannelVolumes: [volume],
        }
    }

    #[test]
    fn a_change_from_elsewhere_is_told_from_an_own_one() {
        let elsewhere = change(&record(0.4, false, GUID::zeroed()));
        assert_eq!(
            elsewhere,
            VolumeChange {
                volume: 0.4,
                muted: false,
                own: false
            }
        );
        let own = change(&record(0.75, true, OWN_CHANGE));
        assert_eq!(
            own,
            VolumeChange {
                volume: 0.75,
                muted: true,
                own: true
            }
        );
    }

    #[test]
    fn a_volume_out_of_range_is_brought_back() {
        assert_eq!(change(&record(1.5, false, GUID::zeroed())).volume, 1.0);
        assert_eq!(change(&record(-0.2, false, GUID::zeroed())).volume, 0.0);
        assert_eq!(change(&record(f32::NAN, false, GUID::zeroed())).volume, 0.0);
    }

    #[test]
    fn only_a_real_number_can_be_set_as_volume() {
        assert_eq!(settable(0.35).unwrap(), 0.35);
        assert_eq!(settable(0.0).unwrap(), 0.0);
        assert_eq!(settable(4.0).unwrap(), 1.0);
        assert_eq!(settable(-1.0).unwrap(), 0.0);
        assert!(settable(f32::NAN).is_err());
        assert!(settable(f32::INFINITY).is_err());
        assert!(settable(f32::NEG_INFINITY).is_err());
    }

    #[test]
    fn the_callback_passes_on_what_windows_reports() {
        let (sender, changes) = mpsc::channel();
        let notify = Box::new(move |change| {
            let _ = sender.send(change);
        });
        let callback = volume_callback(notify, Broken::default());
        let mut data = record(0.3, true, GUID::zeroed());
        // SAFETY: the callback is called the way Windows calls it, with a
        // record that lives through the call, and then with none at all.
        unsafe {
            callback.OnNotify(&mut data).unwrap();
            callback.OnNotify(std::ptr::null_mut()).unwrap();
        }
        drop(callback);
        let seen: Vec<_> = changes.iter().collect();
        assert_eq!(
            seen,
            [VolumeChange {
                volume: 0.3,
                muted: true,
                own: false
            }]
        );
    }

    #[test]
    fn a_panic_stays_on_this_side_and_marks_the_sound_as_broken() {
        let (sender, calls) = mpsc::channel();
        let broken = Broken::default();
        let notify = Box::new(move |_| {
            let _ = sender.send(());
            panic!("a fault in the app");
        });
        let callback = volume_callback(notify, Broken::clone(&broken));
        let mut data = record(0.3, false, GUID::zeroed());
        // SAFETY: called the way Windows calls it, with a record that
        // lives through both calls.
        let answers = unsafe { [(); 2].map(|()| callback.OnNotify(&mut data).is_err()) };
        assert_eq!(answers, [true, true]);
        assert!(broken.load(Ordering::Relaxed));
        drop(callback);
        assert_eq!(calls.iter().count(), 1, "not called again");
    }
}
