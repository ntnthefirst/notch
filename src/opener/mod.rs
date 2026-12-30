//! Opening something outside the notch: an app, a file, a link.
//!
//! Windows sits behind [`Opener`]. A test profile gets the fake, so no
//! test ever starts a program or opens a page in the browser of the user.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemOpener;

use std::path::Path;

use crate::net::HttpsUrl;
use crate::notifications::OpenError;
use crate::strings::{Lang, Text};

/// What was to be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    File,
    Link,
}

/// Something did not open, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotOpened {
    pub kind: Kind,
    pub reason: OpenError,
}

impl NotOpened {
    /// A short sentence for the user. It names nothing: a path or a link
    /// can be private.
    pub fn sentence(&self, lang: Lang) -> String {
        match (self.kind, self.reason) {
            (Kind::App, reason) => reason.sentence(lang),
            (Kind::File, OpenError::NotFound) => Text::FileNotFound.get(lang).to_owned(),
            (Kind::File, OpenError::Failed(code)) => {
                Text::FileOpenFailed.with_code(lang, Some(code))
            }
            (Kind::Link, OpenError::NotFound) => Text::LinkOpenFailed.get(lang).to_owned(),
            (Kind::Link, OpenError::Failed(code)) => {
                Text::LinkOpenFailed.with_code(lang, Some(code))
            }
        }
    }
}

/// What the app asks when the user clicks on something that lives
/// elsewhere. Only ever for such a click: each of these can put a window in
/// front of the user. Opening can take a second, so it belongs on a worker
/// thread.
pub trait Opener: Send + Sync {
    /// Opens the app with this app user model id, the way the Start menu
    /// does.
    fn app(&self, id: &str) -> Result<(), NotOpened>;
    /// Opens a file or folder with the program Windows has for it.
    fn file(&self, path: &Path) -> Result<(), NotOpened>;
    /// Opens a link in the browser. The type is the guard: only `https`,
    /// and only towards the public internet.
    fn link(&self, url: &HttpsUrl) -> Result<(), NotOpened>;
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::fake::{FakeOpener, Opened};
    use super::*;
    use crate::net::Purpose;

    #[test]
    fn what_is_clicked_is_opened_once_and_remembered() {
        let scene = FakeOpener::new();
        let opener: Arc<dyn Opener> = Arc::new(scene.clone());
        let url = HttpsUrl::parse("https://example.com/a#b", Purpose::Link).unwrap();
        opener.app("Sample.App").unwrap();
        opener.file(Path::new(r"C:\Sample\a.txt")).unwrap();
        let worker = std::thread::spawn(move || opener.link(&url));
        worker.join().unwrap().unwrap();
        let opened = [
            Opened::App("Sample.App".to_owned()),
            Opened::File(r"C:\Sample\a.txt".into()),
            Opened::Link("https://example.com/a#b".to_owned()),
        ];
        assert_eq!(scene.opened(), opened);
    }

    #[test]
    fn every_failure_has_a_sentence_that_fits_what_was_clicked() {
        let scene = FakeOpener::new();
        for reason in [OpenError::NotFound, OpenError::Failed(-2_147_024_891)] {
            scene.fail_with(Some(reason));
            let url = HttpsUrl::parse("https://example.com", Purpose::Link).unwrap();
            let failures = [
                scene.app("Sample.App").unwrap_err(),
                scene.file(Path::new(r"C:\Sample\a.txt")).unwrap_err(),
                scene.link(&url).unwrap_err(),
            ];
            for lang in Lang::ALL {
                let said = failures.map(|failure| failure.sentence(lang));
                assert!(said.iter().all(|sentence| !sentence.contains("ample")));
                assert_ne!(said[0], said[1]);
                assert_ne!(said[1], said[2]);
            }
        }
        // What failed did not open.
        assert_eq!(scene.opened(), []);
        assert_eq!(scene.asked(), 6);
    }
}
