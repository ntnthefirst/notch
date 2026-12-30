//! The sound of this PC: the volume and mute of what plays, the outputs
//! there are, and the mute of the microphone.
//!
//! Windows sits behind [`Sound`]. A test profile gets the fake, so no
//! test ever makes the PC louder, silent or deaf.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod shared;
mod system;

pub use shared::Shared;
pub use system::SystemSound;

pub use crate::platform::audio::{DeviceEvent, OutputDevice, VolumeChange};
use crate::strings::{Lang, Text};

/// How loud something is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    /// From silent, 0, to full, 1, on the scale of the volume slider.
    pub volume: f32,
    pub muted: bool,
}

/// What changed, whoever changed it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// The volume or the mute of the output.
    Output(VolumeChange),
    /// The volume or the mute of a microphone.
    Microphone(VolumeChange),
    /// A device came, went, or became the default one. What was read
    /// before no longer holds: read it again.
    Devices(DeviceEvent),
}

/// Told of every change, on a thread of Windows. It must hand the change
/// on and return.
pub type Notify = Box<dyn Fn(Change) + Send + Sync>;

/// Why something about the sound could not be read or changed. The number
/// is the code Windows gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundError {
    /// This PC has nothing to play sound on.
    NoOutput,
    NoMicrophone,
    Output(i32),
    Microphone(i32),
    /// The sound page of Windows Settings did not open.
    Settings(i32),
}

impl SoundError {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        let (text, code) = match self {
            Self::NoOutput => (Text::SoundNoOutput, None),
            Self::NoMicrophone => (Text::SoundNoMicrophone, None),
            Self::Output(code) => (Text::SoundFailed, Some(code)),
            Self::Microphone(code) => (Text::MicrophoneFailed, Some(code)),
            Self::Settings(code) => (Text::SoundSettingsFailed, Some(code)),
        };
        text.with_code(lang, code)
    }
}

/// What the app asks of the sound of the PC. It belongs to the thread that
/// uses it first.
pub trait Sound {
    /// The output that plays now. `None` on a PC without one.
    fn output(&mut self) -> Result<Option<Level>, SoundError>;
    /// Sets the volume, from silent, 0, to full, 1. Leaves mute alone.
    fn set_volume(&mut self, volume: f32) -> Result<(), SoundError>;
    fn set_muted(&mut self, muted: bool) -> Result<(), SoundError>;
    /// Every output that is plugged in and enabled.
    fn outputs(&mut self) -> Result<Vec<OutputDevice>, SoundError>;
    /// Opens the page of Windows Settings where the user picks an output.
    /// Windows has no documented way for an app to change it. Only for a
    /// click by the user.
    fn choose_output(&mut self) -> Result<(), SoundError>;
    /// Whether every microphone apps listen to is muted. `None` on a PC
    /// without a microphone.
    fn microphone_muted(&mut self) -> Result<Option<bool>, SoundError>;
    /// Mutes or unmutes the microphone in every app.
    fn set_microphone_muted(&mut self, muted: bool) -> Result<(), SoundError>;
    /// Tells `notify` of every change from now on, in place of whoever
    /// was told before.
    fn watch(&mut self, notify: Notify) -> Result<(), SoundError>;
    /// Ends that.
    fn stop_watching(&mut self);
}

#[cfg(test)]
mod tests;
