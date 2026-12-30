//! Sound that exists only in memory, for tests and for the test profile.
//! Nothing gets louder, silent or muted outside this process.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Change, DeviceEvent, Level, Notify, OutputDevice, Sound, SoundError, VolumeChange};

/// One thing that was asked of the fake, in the order it was asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    SetVolume(f32),
    SetMuted(bool),
    SetMicrophoneMuted(bool),
    ChooseOutput,
    Watch,
    StopWatching,
}

#[derive(Default)]
struct State {
    output: Option<Level>,
    outputs: Vec<OutputDevice>,
    microphone: Option<Level>,
    failure: Option<SoundError>,
    listener: Option<Rc<Notify>>,
    calls: Vec<Call>,
}

/// A handle to the fake. Clones share one PC, so a test keeps one while
/// the code under test owns the other. It starts without any device.
#[derive(Clone, Default)]
pub struct FakeSound {
    state: Rc<RefCell<State>>,
}

impl FakeSound {
    pub fn new() -> Self {
        Self::default()
    }

    /// Plugs in an output at this level, or takes it away.
    pub fn put_output(&self, output: Option<Level>) {
        self.state.borrow_mut().output = output;
        self.tell(Change::Devices(DeviceEvent::DefaultOutput));
    }

    /// The outputs in the list.
    pub fn put_outputs(&self, outputs: Vec<OutputDevice>) {
        self.state.borrow_mut().outputs = outputs;
        self.tell(Change::Devices(DeviceEvent::Devices));
    }

    /// Plugs in a microphone, muted or not, or takes it away.
    pub fn put_microphone(&self, muted: Option<bool>) {
        let microphone = muted.map(|muted| Level { volume: 1.0, muted });
        self.state.borrow_mut().microphone = microphone;
        self.tell(Change::Devices(DeviceEvent::DefaultMicrophone));
    }

    /// Someone else changes the level of the output, as the volume keys
    /// do.
    pub fn turn(&self, level: Level) {
        self.state.borrow_mut().output = Some(level);
        self.tell(Change::Output(change(level, false)));
    }

    /// Makes every question and every change fail, until told otherwise.
    pub fn fail_with(&self, failure: Option<SoundError>) {
        self.state.borrow_mut().failure = failure;
    }

    /// Reports a change, the way Windows would.
    pub fn tell(&self, change: Change) {
        // Let go of the state first: whoever is told may ask again.
        let listener = self.state.borrow().listener.clone();
        if let Some(listener) = listener {
            listener(change);
        }
    }

    pub fn is_watched(&self) -> bool {
        self.state.borrow().listener.is_some()
    }

    /// The level of the output as it is now.
    pub fn level(&self) -> Option<Level> {
        self.state.borrow().output
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }

    fn asked(&self, call: Call) -> Result<(), SoundError> {
        self.state.borrow_mut().calls.push(call);
        self.check()
    }

    fn check(&self) -> Result<(), SoundError> {
        self.state.borrow().failure.map_or(Ok(()), Err)
    }

    fn change_output(&self, change_it: impl FnOnce(&mut Level)) -> Result<(), SoundError> {
        let level = {
            let mut state = self.state.borrow_mut();
            let level = state.output.as_mut().ok_or(SoundError::NoOutput)?;
            change_it(level);
            *level
        };
        self.tell(Change::Output(change(level, true)));
        Ok(())
    }
}

const fn change(level: Level, own: bool) -> VolumeChange {
    VolumeChange {
        volume: level.volume,
        muted: level.muted,
        own,
    }
}

impl Sound for FakeSound {
    fn output(&mut self) -> Result<Option<Level>, SoundError> {
        self.check()?;
        Ok(self.level())
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), SoundError> {
        self.asked(Call::SetVolume(volume))?;
        self.change_output(|level| level.volume = volume.clamp(0.0, 1.0))
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), SoundError> {
        self.asked(Call::SetMuted(muted))?;
        self.change_output(|level| level.muted = muted)
    }

    fn outputs(&mut self) -> Result<Vec<OutputDevice>, SoundError> {
        self.check()?;
        Ok(self.state.borrow().outputs.clone())
    }

    fn choose_output(&mut self) -> Result<(), SoundError> {
        self.asked(Call::ChooseOutput)
    }

    fn microphone_muted(&mut self) -> Result<Option<bool>, SoundError> {
        self.check()?;
        Ok(self.state.borrow().microphone.map(|level| level.muted))
    }

    fn set_microphone_muted(&mut self, muted: bool) -> Result<(), SoundError> {
        self.asked(Call::SetMicrophoneMuted(muted))?;
        let level = {
            let mut state = self.state.borrow_mut();
            let level = state.microphone.as_mut().ok_or(SoundError::NoMicrophone)?;
            level.muted = muted;
            *level
        };
        self.tell(Change::Microphone(change(level, true)));
        Ok(())
    }

    fn watch(&mut self, notify: Notify) -> Result<(), SoundError> {
        self.asked(Call::Watch)?;
        self.state.borrow_mut().listener = Some(Rc::new(notify));
        Ok(())
    }

    fn stop_watching(&mut self) {
        let mut state = self.state.borrow_mut();
        state.calls.push(Call::StopWatching);
        state.listener = None;
    }
}
