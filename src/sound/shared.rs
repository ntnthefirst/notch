//! One sound port for more than one part of the app.
//!
//! The volume belongs to the media page and to the system page, the
//! microphone to the calls page. Each gets a port of its own, all of them
//! in front of the same real one, and each can watch for changes without
//! taking that from the others.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use super::{Level, Notify, OutputDevice, Sound, SoundError};

type Listeners = Arc<Mutex<Vec<(usize, Notify)>>>;

struct Port {
    sound: Box<dyn Sound>,
    listeners: Listeners,
    /// The number of the last port that was handed out.
    issued: usize,
}

/// A port in front of a shared one. Cloning makes another.
pub struct Shared {
    port: Rc<RefCell<Port>>,
    number: usize,
}

impl Shared {
    pub fn new(sound: Box<dyn Sound>) -> Self {
        Self {
            port: Rc::new(RefCell::new(Port {
                sound,
                listeners: Listeners::default(),
                issued: 0,
            })),
            number: 0,
        }
    }

    /// Asks the real port. The ports live on one thread and never call
    /// each other, so it is always free.
    fn ask<T>(&self, ask: impl FnOnce(&mut (dyn Sound + 'static)) -> T) -> T {
        ask(self.port.borrow_mut().sound.as_mut())
    }

    /// Takes away the listener of this port. Returns whether any is left.
    fn forget(&self, port: &Port) -> bool {
        let mut listeners = lock(&port.listeners);
        listeners.retain(|(number, _)| *number != self.number);
        !listeners.is_empty()
    }
}

fn lock(listeners: &Listeners) -> std::sync::MutexGuard<'_, Vec<(usize, Notify)>> {
    // A listener that panicked left the list as it was.
    listeners.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Clone for Shared {
    fn clone(&self) -> Self {
        let number = {
            let mut port = self.port.borrow_mut();
            port.issued += 1;
            port.issued
        };
        Self {
            port: Rc::clone(&self.port),
            number,
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.stop_watching();
    }
}

impl Sound for Shared {
    fn output(&mut self) -> Result<Option<Level>, SoundError> {
        self.ask(Sound::output)
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), SoundError> {
        self.ask(|sound| sound.set_volume(volume))
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), SoundError> {
        self.ask(|sound| sound.set_muted(muted))
    }

    fn outputs(&mut self) -> Result<Vec<OutputDevice>, SoundError> {
        self.ask(Sound::outputs)
    }

    fn choose_output(&mut self) -> Result<(), SoundError> {
        self.ask(Sound::choose_output)
    }

    fn microphone_muted(&mut self) -> Result<Option<bool>, SoundError> {
        self.ask(Sound::microphone_muted)
    }

    fn set_microphone_muted(&mut self, muted: bool) -> Result<(), SoundError> {
        self.ask(|sound| sound.set_microphone_muted(muted))
    }

    fn watch(&mut self, notify: Notify) -> Result<(), SoundError> {
        let mut port = self.port.borrow_mut();
        let is_watched = self.forget(&port);
        lock(&port.listeners).push((self.number, notify));
        if is_watched {
            return Ok(());
        }
        let listeners = Arc::clone(&port.listeners);
        let tell = move |change| {
            for (_, notify) in lock(&listeners).iter() {
                notify(change);
            }
        };
        let watched = port.sound.watch(Box::new(tell));
        if watched.is_err() {
            self.forget(&port);
        }
        watched
    }

    fn stop_watching(&mut self) {
        let mut port = self.port.borrow_mut();
        let was_watched = !lock(&port.listeners).is_empty();
        if was_watched && !self.forget(&port) {
            port.sound.stop_watching();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use super::super::fake::{Call, FakeSound};
    use super::super::{Change, DeviceEvent};
    use super::*;

    fn listen(port: &mut Shared) -> Receiver<Change> {
        let (sender, heard) = mpsc::channel();
        let sender = Mutex::new(sender);
        port.watch(Box::new(move |change| {
            let sender = sender.lock().unwrap();
            let _ = sender.send(change);
        }))
        .unwrap();
        heard
    }

    #[test]
    fn every_port_hears_every_change_until_it_stops() {
        let scene = FakeSound::new();
        let mut media = Shared::new(Box::new(scene.clone()));
        let mut calls = media.clone();
        let (first, second) = (listen(&mut media), listen(&mut calls));
        // Listening again takes the place of the first time.
        let first_again = listen(&mut media);
        let change = Change::Devices(DeviceEvent::DefaultMicrophone);
        scene.put_microphone(Some(true));
        assert!(first.try_recv().is_err());
        assert_eq!(first_again.try_recv(), Ok(change));
        assert_eq!(second.try_recv(), Ok(change));
        assert_eq!(calls.microphone_muted(), Ok(Some(true)));

        media.stop_watching();
        scene.put_microphone(None);
        assert!(first_again.try_recv().is_err());
        assert_eq!(second.try_recv(), Ok(change));
        // One watch of the real port for all of them, and it ends with
        // the last.
        assert_eq!(scene.calls(), [Call::Watch]);
        drop(calls);
        assert_eq!(scene.calls(), [Call::Watch, Call::StopWatching]);
    }
}
