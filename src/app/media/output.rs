//! The output that plays: how loud it is and what it is called.

use super::news::{News, Teller};
use crate::pages::Sound as Level;
use crate::sound::{Sound, SoundError};

pub(super) struct Output {
    pub port: Box<dyn Sound>,
    pub level: Option<Level>,
    /// What it is called, while a page shows that. Empty when Windows has
    /// no name for it.
    pub name: Option<String>,
}

impl Output {
    pub fn new(port: Box<dyn Sound>) -> Self {
        Self {
            port,
            level: None,
            name: None,
        }
    }

    pub fn watch(&mut self, teller: &Teller) -> Result<(), SoundError> {
        let teller = teller.clone();
        let told = Box::new(move |change| teller.tell(News::Sound(change)));
        self.read_level();
        self.port.watch(told)
    }

    /// What cannot be read is said when the user tries to change it.
    pub fn read_level(&mut self) {
        let level = self.port.output().ok().flatten();
        self.level = level.map(|level| Level {
            volume: level.volume,
            muted: level.muted,
        });
    }

    /// Looks up the name, when it is `wanted`.
    pub fn read_name(&mut self, wanted: bool) {
        self.name = None;
        if wanted && self.level.is_some() {
            let outputs = self.port.outputs().unwrap_or_default();
            let default = outputs.into_iter().find(|output| output.is_default);
            self.name = Some(default.map(|output| output.name).unwrap_or_default());
        }
    }

    /// The level shows what was asked for at once; Windows reports it a
    /// moment later.
    pub fn set_volume(&mut self, volume: f32) -> Result<(), SoundError> {
        self.port.set_volume(volume)?;
        if let Some(level) = &mut self.level {
            level.volume = volume;
        }
        Ok(())
    }

    pub fn set_muted(&mut self, muted: bool) -> Result<(), SoundError> {
        self.port.set_muted(muted)?;
        if let Some(level) = &mut self.level {
            level.muted = muted;
        }
        Ok(())
    }
}
