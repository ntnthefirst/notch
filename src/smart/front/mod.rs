//! The window in front: whose it is, what is selected in it, and when
//! another takes its place.
//!
//! Windows sits behind [`Front`]. A test profile gets the fake, so no
//! test ever looks at what the user is working in.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;
mod watch;

pub use system::SystemFront;
pub use watch::Watcher;

use std::path::PathBuf;

pub use crate::platform::window::WindowId;
use crate::strings::{Lang, Text};

/// A window of another program that is in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontWindow {
    pub window: WindowId,
    /// The file name of its program, such as `chrome.exe`. Empty when
    /// Windows will not say, as for some protected programs.
    pub process: String,
    /// The class name of the window.
    pub window_class: String,
}

/// The selection could not be read. Holds the code Windows gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unread(pub i32);

impl Unread {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        Text::SelectionUnread.with_code(lang, Some(self.0))
    }
}

/// What the app asks about the window in front. Every question only
/// looks.
pub trait Front: Send + Sync {
    /// The window in front right now. `None` when there is none, as during
    /// a switch between two windows, and when it is a window of this app.
    fn current(&self) -> Option<FrontWindow>;
    /// The files and folders selected in a folder window of Explorer, in
    /// its own order and at most `most` of them. Empty for any other
    /// window. Explorer answers, so this belongs on a worker thread.
    fn selected_files(&self, window: WindowId, most: usize) -> Result<Vec<PathBuf>, Unread>;
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::fake::FakeFront;
    use super::*;

    const FOLDER: WindowId = WindowId::from_raw(3);

    #[test]
    fn a_worker_reads_the_selection_of_the_window_in_front() {
        let scene = FakeFront::new();
        let front: Arc<dyn Front> = Arc::new(scene.clone());
        assert_eq!(front.current(), None);
        let folder = FrontWindow {
            window: FOLDER,
            process: "explorer.exe".to_owned(),
            window_class: "CabinetWClass".to_owned(),
        };
        scene.put(Some(folder.clone()));
        let files: Vec<PathBuf> = vec![r"C:\Sample\a.txt".into(), r"C:\Sample\b.txt".into()];
        scene.select(Ok(files.clone()));
        assert_eq!(front.current(), Some(folder));
        let read = std::thread::spawn(move || {
            let other = front.selected_files(WindowId::from_raw(4), 9);
            (front.selected_files(FOLDER, 1), other)
        });
        let (selected, other) = read.join().unwrap();
        assert_eq!(selected, Ok(vec![files[0].clone()]));
        assert_eq!(other, Ok(Vec::new()));
    }

    #[test]
    fn a_selection_that_cannot_be_read_is_said() {
        let scene = FakeFront::new();
        let failure = Unread(-2_147_024_891);
        scene.select(Err(failure));
        assert_eq!(scene.selected_files(FOLDER, 9), Err(failure));
        for lang in Lang::ALL {
            assert!(failure.sentence(lang).ends_with("(0x80070005)"));
        }
    }
}
