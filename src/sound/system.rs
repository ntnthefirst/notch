//! The real sound: the default devices of Windows.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::E_FAIL;
use windows::core::Error;

use super::{Change, DeviceEvent, Level, Notify, OutputDevice, Sound, SoundError};
use crate::platform::audio::{self, Broken, DeviceWatch, Devices, Endpoint, VolumeWatch};
use crate::platform::com::{Apartment, Threading};

/// The sound devices of this PC. Making it asks nothing; Windows is
/// reached by the first question.
#[derive(Default)]
pub struct SystemSound {
    // Dropped in this order: what listens, then what it listens to.
    watching: Option<Watching>,
    open: Option<Open>,
}

/// The devices, with COM on the thread that asks for as long as they are
/// used.
struct Open {
    devices: Devices,
    _apartment: Apartment,
}

struct Watching {
    levels: Vec<VolumeWatch>,
    _devices: DeviceWatch,
    notify: Arc<Notify>,
    /// Another device is the default one now, so the levels that are
    /// listened to are those of the old one.
    moved: Arc<AtomicBool>,
    /// Something panicked while Windows told of a change.
    broken: Broken,
}

impl SystemSound {
    fn devices(&mut self) -> Result<&Devices, Error> {
        let broken = |watching: &Watching| watching.broken.load(Ordering::Relaxed);
        if self.watching.as_ref().is_some_and(broken) {
            return Err(E_FAIL.into());
        }
        if self.open.is_none() {
            let apartment = Apartment::enter(Threading::Single)?;
            self.open = Some(Open {
                devices: Devices::open()?,
                _apartment: apartment,
            });
        }
        // Just filled when it was empty.
        let open = self.open.as_ref().ok_or_else(Error::empty)?;
        Ok(&open.devices)
    }

    fn output_device(&mut self) -> Result<Endpoint, SoundError> {
        let device = self.devices().and_then(Devices::default_output);
        device.map_err(output)?.ok_or(SoundError::NoOutput)
    }

    /// Listens to the default devices of this moment, when the ones that
    /// were listened to no longer are.
    fn follow(&mut self) -> Result<(), Error> {
        let Some(watching) = &self.watching else {
            return Ok(());
        };
        if !watching.moved.swap(false, Ordering::Relaxed) {
            return Ok(());
        }
        let notify = Arc::clone(&watching.notify);
        let broken = Broken::clone(&watching.broken);
        let levels = listen(self.devices()?, &broken, &notify)?;
        if let Some(watching) = &mut self.watching {
            watching.levels = levels;
        }
        Ok(())
    }
}

/// Listens to the level of the output and of the microphones.
fn listen(
    devices: &Devices,
    broken: &Broken,
    notify: &Arc<Notify>,
) -> Result<Vec<VolumeWatch>, Error> {
    let mut levels = Vec::new();
    if let Some(output) = devices.default_output()? {
        let notify = Arc::clone(notify);
        levels.push(output.watch(broken, move |change| notify(Change::Output(change)))?);
    }
    for microphone in devices.default_microphones()? {
        let notify = Arc::clone(notify);
        levels.push(microphone.watch(broken, move |change| notify(Change::Microphone(change)))?);
    }
    Ok(levels)
}

fn output(error: Error) -> SoundError {
    SoundError::Output(error.code().0)
}

fn microphone(error: Error) -> SoundError {
    SoundError::Microphone(error.code().0)
}

fn level(device: &Endpoint) -> Result<Level, Error> {
    Ok(Level {
        volume: device.volume()?,
        muted: device.is_muted()?,
    })
}

impl Sound for SystemSound {
    fn output(&mut self) -> Result<Option<Level>, SoundError> {
        self.follow().map_err(output)?;
        let device = self.devices().and_then(Devices::default_output);
        let device = device.map_err(output)?;
        device.as_ref().map(level).transpose().map_err(output)
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), SoundError> {
        self.output_device()?.set_volume(volume).map_err(output)
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), SoundError> {
        self.output_device()?.set_muted(muted).map_err(output)
    }

    fn outputs(&mut self) -> Result<Vec<OutputDevice>, SoundError> {
        self.devices().and_then(Devices::outputs).map_err(output)
    }

    fn choose_output(&mut self) -> Result<(), SoundError> {
        audio::open_sound_settings().map_err(|error| SoundError::Settings(error.code().0))
    }

    fn microphone_muted(&mut self) -> Result<Option<bool>, SoundError> {
        self.follow().map_err(microphone)?;
        let devices = self.devices().and_then(Devices::default_microphones);
        let devices = devices.map_err(microphone)?;
        // One that is not muted is one that hears the user.
        let mut all = (!devices.is_empty()).then_some(true);
        for device in &devices {
            let muted = device.is_muted().map_err(microphone)?;
            all = all.map(|all| all && muted);
        }
        Ok(all)
    }

    fn set_microphone_muted(&mut self, muted: bool) -> Result<(), SoundError> {
        let devices = self.devices().and_then(Devices::default_microphones);
        let devices = devices.map_err(microphone)?;
        if devices.is_empty() {
            return Err(SoundError::NoMicrophone);
        }
        // Every one is tried, also after one that refused: with a call
        // going on, one muted microphone is better than none.
        let mut outcome = Ok(());
        for device in &devices {
            outcome = outcome.and(device.set_muted(muted).map_err(microphone));
        }
        outcome
    }

    fn watch(&mut self, notify: Notify) -> Result<(), SoundError> {
        self.stop_watching();
        let notify = Arc::new(notify);
        let moved = Arc::new(AtomicBool::new(false));
        let broken = Broken::default();
        let devices = self.devices().map_err(output)?;
        let (told, moving) = (Arc::clone(&notify), Arc::clone(&moved));
        let watch = devices.watch(&broken, move |event| {
            if event != DeviceEvent::Devices {
                moving.store(true, Ordering::Relaxed);
            }
            told(Change::Devices(event));
        });
        let watching = Watching {
            levels: listen(devices, &broken, &notify).map_err(output)?,
            _devices: watch.map_err(output)?,
            notify,
            moved,
            broken,
        };
        self.watching = Some(watching);
        Ok(())
    }

    fn stop_watching(&mut self) {
        self.watching = None;
    }
}
