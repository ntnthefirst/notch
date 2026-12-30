//! Reading and setting the brightness of the screens of this PC.
//!
//! Windows sits behind [`Dimmer`]. A test profile gets the fake, so no
//! test ever changes how bright a real screen is.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemDimmer;

use super::brightness::{Percent, Refusal, Screen};

/// What the app asks of the screens. A monitor answers over its cable and
/// takes its time, so this belongs on a worker thread, where it can be
/// moved to.
pub trait Dimmer: Send {
    /// The screens as they stood at the last reading: the built-in one
    /// first, then the plugged-in ones. The first call finds them. No
    /// screen that can be dimmed is an answer like any other.
    fn screens(&mut self) -> Vec<Screen>;
    /// Reads every brightness again, for when it may have been changed
    /// with the buttons on a monitor or the keys of a laptop.
    fn refresh(&mut self);
    /// Finds the screens again, for when Windows says that one came or
    /// went.
    fn reconnect(&mut self);
    /// Sets the brightness of the screen at `index` in the list and
    /// returns where it landed: the nearest value the screen supports.
    /// Only for something the user did.
    fn set(&mut self, index: usize, wanted: Percent) -> Result<Percent, Refusal>;
}

#[cfg(test)]
mod tests {
    use super::fake::{Call, FakeDimmer};
    use super::*;
    use crate::system::brightness::Kind;

    fn screen(brightness: Result<Percent, Refusal>) -> Screen {
        Screen {
            kind: Kind::External,
            name: "Sample".to_owned(),
            brightness,
        }
    }

    #[test]
    fn a_screen_takes_what_it_is_told_and_a_worker_can_tell_it() {
        let scene = FakeDimmer::new();
        let mut dimmer: Box<dyn Dimmer> = Box::new(scene.clone());
        assert!(dimmer.screens().is_empty());
        scene.put(vec![
            screen(Ok(Percent::new(30))),
            screen(Err(Refusal::NotSupported)),
        ]);
        let landed = std::thread::spawn(move || {
            [
                dimmer.set(0, Percent::new(70)),
                dimmer.set(1, Percent::MAX),
                dimmer.set(2, Percent::MAX),
            ]
        });
        let none = Err(Refusal::NotSupported);
        assert_eq!(landed.join().unwrap(), [Ok(Percent::new(70)), none, none]);
        assert_eq!(scene.clone().screens()[0].brightness, Ok(Percent::new(70)));
        assert_eq!(scene.calls().len(), 3);
    }

    #[test]
    fn a_screen_that_does_not_listen_stays_as_it_was() {
        let scene = FakeDimmer::new();
        let mut dimmer = scene.clone();
        scene.put(vec![screen(Ok(Percent::new(30)))]);
        scene.fail(true);
        assert_eq!(dimmer.set(0, Percent::MAX), Err(Refusal::Failed));
        assert_eq!(dimmer.screens()[0].brightness, Ok(Percent::new(30)));
        dimmer.refresh();
        dimmer.reconnect();
        let calls = [Call::Set(0, Percent::MAX), Call::Refresh, Call::Reconnect];
        assert_eq!(scene.calls(), calls);
    }
}
