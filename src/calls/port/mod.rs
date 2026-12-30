//! What tells of a call: who uses the microphone and the camera, and
//! which windows are open. And going back to the window of the call.
//!
//! Windows sits behind [`Port`]. A test profile gets the fake, so no test
//! ever reads what the user is doing or pulls a window in front of them.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemCalls;

use super::{NotRaised, OpenWindow, Usage, WindowId};
use crate::strings::{Lang, Text};

/// Told each time the records of use change, on a thread of its own. It
/// must hand that on and return.
pub type Notify = Box<dyn FnMut() + Send>;

/// The records of use could not be read or followed. Holds the code
/// Windows gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unread(pub i32);

impl Unread {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        Text::CallsUnread.with_code(lang, Some(self.0))
    }
}

/// What the app asks about calls.
pub trait Port {
    /// Who uses the microphone and the camera, and who did.
    fn usage(&self) -> Result<Vec<Usage>, Unread>;
    /// Starts telling `notify` when that changes, in place of whoever was
    /// told before. Read it again in answer.
    fn watch(&mut self, notify: Notify) -> Result<(), Unread>;
    /// Ends that. When it returns, `notify` is not called again.
    fn stop(&mut self);
    /// Every visible window, front to back.
    fn windows(&self) -> Vec<OpenWindow>;
    /// Brings a window in front, restoring it first when it is minimised.
    /// Only for the click on "return to call": it changes what the user
    /// is looking at.
    fn bring_to_front(&self, window: WindowId) -> Result<(), NotRaised>;
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::fake::FakeCalls;
    use super::*;
    use crate::calls::{AppRef, Device};

    const MEETING: WindowId = WindowId(7);

    fn window() -> OpenWindow {
        OpenWindow {
            id: MEETING,
            process: "sample.exe".to_owned(),
            title: "Sample".to_owned(),
            class: "Sample".to_owned(),
        }
    }

    #[test]
    fn a_change_is_told_and_read_until_the_watch_ends() {
        let scene = FakeCalls::new();
        let mut port: Box<dyn Port> = Box::new(scene.clone());
        assert_eq!(port.usage(), Ok(Vec::new()));
        let (sender, told) = mpsc::channel();
        let notify = move || {
            let _ = sender.send(());
        };
        port.watch(Box::new(notify)).unwrap();
        let usage = Usage {
            device: Device::Microphone,
            app: AppRef::Packaged("Sample".to_owned()),
            started_unix_ms: 5,
            stopped_unix_ms: 0,
        };
        scene.put_usage(Ok(vec![usage.clone()]));
        assert_eq!(port.usage(), Ok(vec![usage]));
        port.stop();
        scene.put_usage(Ok(Vec::new()));
        assert_eq!(told.iter().count(), 1);
        assert!(!scene.is_watched());
    }

    #[test]
    fn a_window_is_raised_only_while_it_is_there() {
        let scene = FakeCalls::new();
        let port: Box<dyn Port> = Box::new(scene.clone());
        assert_eq!(port.bring_to_front(MEETING), Err(NotRaised::Gone));
        scene.put_windows(vec![window()]);
        assert_eq!(port.windows(), [window()]);
        assert_eq!(port.bring_to_front(MEETING), Ok(()));
        scene.refuse(true);
        assert_eq!(port.bring_to_front(MEETING), Err(NotRaised::Refused));
        assert_eq!(scene.raised(), [MEETING]);
        for lang in Lang::ALL {
            let [gone, refused] =
                [NotRaised::Gone, NotRaised::Refused].map(|reason| reason.sentence(lang));
            assert_ne!(gone, refused);
        }
    }

    #[test]
    fn records_that_cannot_be_read_are_said() {
        let scene = FakeCalls::new();
        let mut port = scene.clone();
        let failure = Unread(-2_147_024_891);
        scene.put_usage(Err(failure));
        assert_eq!(port.usage(), Err(failure));
        assert_eq!(port.watch(Box::new(|| {})), Err(failure));
        for lang in Lang::ALL {
            assert!(failure.sentence(lang).ends_with("(0x80070005)"));
        }
    }
}
