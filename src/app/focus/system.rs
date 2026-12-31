//! The sources of the system view and what it changes: volume, screens,
//! power, the installed apps and the window in front.

use super::worker::{Done, Job};
use super::{FocusPart, Handed};
use crate::focus::Nudge;
use crate::media::SessionId;
use crate::pages::context::Sound as Level;
use crate::pages::focus::Apps;
use crate::smart::context::{self, AppClass, Foreground};
use crate::sound::{Sound, SoundError};
use crate::system::brightness::{Percent, Refusal};
use crate::system::launcher::Catalog;
use crate::system::quick::{self, Action};

impl FocusPart {
    /// The system view comes on screen, or leaves it. Only while it is on
    /// is anything read.
    pub fn show(&mut self, on: bool, sound: &mut dyn Sound) {
        if on == self.showing {
            return;
        }
        self.showing = on;
        if !on {
            self.system.level_note = None;
            self.system.launch_note = None;
            self.system.quick_note = None;
            return;
        }
        if let Err(error) = self.meters.listen() {
            self.system.level_note = Some(error.sentence(self.lang));
        }
        self.power_changed();
        self.sound_changed(sound);
        self.worker.send(Job::Screens { reconnect: false });
        if !matches!(self.system.apps, Apps::Ready(_)) {
            self.system.apps = Apps::Loading;
            self.worker.send(Job::Apps);
        }
        self.front_looked();
        self.list_tiles();
    }

    /// Reads the volume and the microphone again.
    pub fn sound_changed(&mut self, sound: &mut dyn Sound) {
        match sound.output() {
            Ok(output) => {
                self.sound = output.map(|level| Level {
                    volume: level.volume,
                    muted: level.muted,
                });
            }
            Err(error) => {
                self.sound = None;
                self.system.level_note = Some(error.sentence(self.lang));
            }
        }
        match sound.microphone_muted() {
            Ok(muted) => self.system.microphone_muted = muted,
            Err(error) => {
                self.system.microphone_muted = None;
                self.system.quick_note = Some(error.sentence(self.lang));
            }
        }
    }

    pub(super) fn after_sound(&mut self, done: Result<(), SoundError>, sound: &mut dyn Sound) {
        self.system.level_note = None;
        self.sound_changed(sound);
        if let Err(error) = done {
            self.system.level_note = Some(error.sentence(self.lang));
        }
    }

    /// Reads the power state again, for when Windows says it changed.
    pub fn power_changed(&mut self) {
        match self.meters.power() {
            Ok(reading) => {
                self.power.update(&reading);
                let power = self.power.power();
                self.system.battery = power.and_then(|power| power.battery);
                self.system.saver = power.is_some_and(|power| power.saver);
            }
            Err(error) => {
                self.system.battery = None;
                self.system.level_note = Some(error.sentence(self.lang));
            }
        }
    }

    /// A screen came or went.
    pub fn screens_changed(&mut self) {
        if self.showing {
            self.worker.send(Job::Screens { reconnect: true });
        }
    }

    pub(super) fn dim(&mut self, screen: usize, percent: Percent) {
        let known = self.system.screens.get_mut(screen);
        let Some(known) = known.filter(|known| known.brightness.is_ok()) else {
            return;
        };
        // The slider follows the finger; the screen says later where it
        // landed.
        known.brightness = Ok(percent);
        self.system.level_note = None;
        self.worker.send(Job::Dim { screen, percent });
    }

    pub(super) fn open(&mut self, id: &str) {
        self.system.launch_note = None;
        *self.system.launches.entry(id.to_owned()).or_default() += 1;
        self.worker.send(Job::Open(id.to_owned()));
    }

    /// Another window came to the front. Gives the nudge when one is due.
    pub fn front_changed(&mut self, now_ms: u64) -> Option<Nudge> {
        let nudge = self.watch_front(now_ms);
        if self.showing {
            self.front_looked();
        }
        nudge
    }

    /// The program the quick actions are for.
    pub fn process(&self) -> Option<&str> {
        let window = self.window.as_ref()?;
        Some(&window.process)
    }

    /// The session that plays a video in that program. Returns whether
    /// that is news.
    pub fn set_video(&mut self, video: Option<SessionId>) -> bool {
        if video == self.video {
            return false;
        }
        self.video = video;
        self.offer();
        true
    }

    fn front_looked(&mut self) {
        // With no window, or one of our own, the last one stays.
        if let Some(window) = self.front.current() {
            if self.window.as_ref().map(|known| known.window) != Some(window.window) {
                self.selected.clear();
                self.system.quick_note = None;
            }
            self.window = Some(window);
        }
        if let Some(window) = &self.window {
            let class = context::classify(&window.process, &window.window_class);
            if class == AppClass::Files {
                self.worker.send(Job::Selected(window.window));
            }
        }
        self.offer();
    }

    /// Works out the quick actions for the window that is kept.
    fn offer(&mut self) {
        self.name_front();
        self.system.quick = self.window.as_ref().map_or_else(Vec::new, |window| {
            quick::actions(&Foreground {
                process: &window.process,
                window_class: &window.window_class,
                video_playing: self.video.is_some(),
                selected_files: self.selected.len(),
            })
        });
    }

    pub(super) fn quick(&mut self, action: Action, sound: &mut dyn Sound) -> Option<Handed> {
        let ready = self
            .system
            .quick
            .iter()
            .any(|quick| quick.action == action && quick.is_ready());
        if !ready {
            return None;
        }
        if action == Action::MuteMicrophone {
            if let Some(muted) = self.system.microphone_muted {
                let done = sound.set_microphone_muted(!muted);
                self.system.quick_note = None;
                self.sound_changed(sound);
                if let Err(error) = done {
                    self.system.quick_note = Some(error.sentence(self.lang));
                }
            }
            return None;
        }
        Some(Handed {
            action,
            window: self.window.clone()?,
            files: self.selected.clone(),
            video: self.video,
        })
    }

    /// Takes in what the worker found. Returns whether anything changed.
    pub fn receive(&mut self) -> bool {
        let mut changed = self.icons_arrived();
        while let Some(done) = self.worker.next() {
            self.take_in(done);
            changed = true;
        }
        changed
    }

    fn take_in(&mut self, done: Done) {
        match done {
            // While the slider is still moving, what a screen said about an
            // earlier place would pull it back.
            Done::Screens { .. } if self.worker.dimming() => {}
            Done::Screens { screens, refused } => {
                let unread = screens
                    .iter()
                    .any(|screen| screen.brightness == Err(Refusal::Failed));
                self.system.screens = screens;
                if refused || unread {
                    let sentence = Refusal::Failed.text().get(self.lang);
                    self.system.level_note = Some(sentence.to_owned());
                }
            }
            Done::Apps(Ok(apps)) => {
                self.system.apps = Apps::Ready(Catalog::new(apps));
                self.list_tiles();
            }
            Done::Apps(Err(error)) => {
                self.system.apps = Apps::Failed(error.sentence(self.lang));
            }
            Done::Opened(result) => {
                self.system.launch_note = result.err().map(|error| error.sentence(self.lang));
            }
            Done::Selected(window, selected) => {
                if self.window.as_ref().map(|front| front.window) == Some(window) {
                    match selected {
                        Ok(files) => self.selected = files,
                        Err(error) => {
                            self.selected.clear();
                            self.system.quick_note = Some(error.sentence(self.lang));
                        }
                    }
                    self.offer();
                }
            }
        }
    }

    /// Waits for everything that was asked of the worker, for tests.
    #[cfg(test)]
    pub fn finish_work(&mut self) {
        while let Some(done) = self.worker.wait() {
            self.take_in(done);
        }
    }
}
