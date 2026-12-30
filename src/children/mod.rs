//! Running a helper program, such as the one that makes a ZIP.
//!
//! Windows sits behind [`Children`]. A test profile gets the fake, so no
//! test ever starts a program that is part of what it tests.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemChildren;

use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub use crate::platform::process::{Command, Failure, Output};
use crate::strings::Text;

/// How the app runs a helper program. The program shows no window, works
/// below normal priority and is stopped when it takes too long.
pub trait Children: Send + Sync {
    /// Runs the program to its end and returns what it wrote. Setting
    /// `cancel` stops it, and so does taking longer than `timeout`. `tick`
    /// is called now and then while it is busy, for progress. It can take
    /// minutes, so it belongs on a worker thread.
    fn run(
        &self,
        command: &Command,
        timeout: Duration,
        cancel: &AtomicBool,
        tick: &mut dyn FnMut(),
    ) -> Result<Output, Failure>;
}

/// What to tell the user about a program that did not run to its end.
/// `None` when they stopped it themselves.
pub const fn sentence(failure: &Failure) -> Option<Text> {
    match failure {
        Failure::Failed(_) => Some(Text::ConvertFailed),
        Failure::TimedOut => Some(Text::ConvertTooSlow),
        Failure::Cancelled => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use windows::Win32::Foundation::E_FAIL;

    use super::fake::FakeChildren;
    use super::*;

    const PATIENCE: Duration = Duration::from_secs(1);

    fn command() -> Command {
        Command::new(r"C:\Sample\sample.exe").arg("--sample")
    }

    #[test]
    fn a_program_answers_from_the_script_and_ticks_on_the_way() {
        let scene = FakeChildren::new();
        let children: Arc<dyn Children> = Arc::new(scene.clone());
        let output = Output {
            code: 2,
            stdout: b"done".to_vec(),
            stderr: Vec::new(),
        };
        scene.answer(Ok(output.clone()));
        let mut ticks = 0;
        let cancel = AtomicBool::new(false);
        let answer = children.run(&command(), PATIENCE, &cancel, &mut || ticks += 1);
        assert_eq!(answer.unwrap(), output);
        assert_eq!(ticks, 1);
        // Nothing scripted: it ran and said nothing.
        let quiet = children
            .run(&command(), PATIENCE, &cancel, &mut || {})
            .unwrap();
        assert_eq!((quiet.code, quiet.stdout.len()), (0, 0));
        let asked = scene.asked();
        assert_eq!(asked.len(), 2);
        assert!(format!("{:?}", asked[0]).contains("--sample"));
    }

    #[test]
    fn a_program_that_does_not_finish_says_why() {
        let scene = FakeChildren::new();
        let cancel = AtomicBool::new(false);
        for failure in [Failure::TimedOut, Failure::Failed(E_FAIL.into())] {
            let expected = sentence(&failure);
            assert!(expected.is_some());
            scene.answer(Err(failure));
            let answer = scene.run(&command(), PATIENCE, &cancel, &mut || {});
            assert_eq!(sentence(&answer.unwrap_err()), expected);
        }
        cancel.store(true, Ordering::Relaxed);
        let answer = scene.run(&command(), PATIENCE, &cancel, &mut || {});
        assert_eq!(sentence(&answer.unwrap_err()), None);
    }
}
