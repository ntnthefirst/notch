//! Hearing what the PC plays, for the waveform.
//!
//! Windows sits behind [`Listening`]. A test profile gets the fake, so no
//! test ever listens to what the user hears.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemListening;

pub use crate::platform::loopback::Capture;
use crate::strings::{Lang, Text};

/// Told of every new set of bars, on a thread of its own. It must hand
/// them on and return.
pub type Notify = Box<dyn FnMut(Capture<'_>) + Send>;

/// Listening did not start. Holds the code Windows gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deaf(pub i32);

impl Deaf {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        Text::WaveformFailed.with_code(lang, Some(self.0))
    }
}

/// What a report has to tell the user. `None` while there are bars.
pub fn failure(capture: &Capture<'_>) -> Option<Deaf> {
    match capture {
        Capture::Levels(_) => None,
        Capture::Lost(error) => Some(Deaf(error.code().0)),
    }
}

/// What the waveform asks of the sound that plays.
pub trait Listening {
    /// Starts turning what plays into `bands` bars, in place of whoever
    /// listened before. It stays with the output that is the default now:
    /// start again when another one is.
    fn start(&mut self, bands: usize, notify: Notify) -> Result<(), Deaf>;
    /// Ends that. When it returns, nothing is heard any more.
    fn stop(&mut self);
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use windows::Win32::Foundation::E_FAIL;

    use super::fake::FakeListening;
    use super::*;

    #[test]
    fn bars_arrive_until_listening_stops() {
        let scene = FakeListening::new();
        let mut listening: Box<dyn Listening> = Box::new(scene.clone());
        let (sender, heard) = mpsc::channel();
        let notify = move |capture: Capture<'_>| {
            if let Capture::Levels(levels) = capture {
                let _ = sender.send(levels.to_vec());
            }
        };
        listening.start(3, Box::new(notify)).unwrap();
        assert_eq!(scene.bands(), Some(3));
        scene.play(&[0.1, 0.5, 0.2]);
        listening.stop();
        scene.play(&[0.9, 0.9, 0.9]);
        assert_eq!(heard.iter().collect::<Vec<_>>(), [[0.1, 0.5, 0.2]]);
        assert_eq!(scene.bands(), None);
        assert_eq!(scene.starts(), 1);
    }

    #[test]
    fn what_cannot_be_heard_is_said_in_a_sentence() {
        let scene = FakeListening::new();
        let mut listening = scene.clone();
        scene.fail_with(Some(Deaf(E_FAIL.0)));
        let refused = listening.start(3, Box::new(|_| {})).unwrap_err();
        assert_eq!(scene.bands(), None);
        for lang in Lang::ALL {
            let said = refused.sentence(lang);
            assert!(said.ends_with("(0x80004005)"), "{said}");
            let lost = Capture::Lost(E_FAIL.into());
            let told = failure(&lost).map(|why| why.sentence(lang));
            assert_eq!(told, Some(said));
            assert_eq!(failure(&Capture::Levels(&[])), None);
        }
    }
}
