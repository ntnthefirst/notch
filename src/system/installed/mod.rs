//! The list of installed apps, for the launcher.
//!
//! Windows sits behind [`Installed`]. A test profile gets the fake, so no
//! test ever reads which programs the user has.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemInstalled;

use super::launcher::App;
use crate::strings::{Lang, Text};

/// The apps could not be listed. Holds the code Windows gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unlisted(pub i32);

impl Unlisted {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        Text::LauncherListFailed.with_code(lang, Some(self.0))
    }
}

/// Where the launcher gets the apps from.
pub trait Installed: Send + Sync {
    /// Every app in the Start menu, as Windows lists them. It can take
    /// seconds, so call it on a worker thread and keep the result.
    fn list(&self) -> Result<Vec<App>, Unlisted>;
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::fake::FakeInstalled;
    use super::*;
    use crate::system::launcher::Catalog;

    #[test]
    fn a_worker_lists_what_the_script_installed() {
        let scene = FakeInstalled::new();
        let installed: Arc<dyn Installed> = Arc::new(scene.clone());
        assert_eq!(installed.list(), Ok(Vec::new()));
        let app = App {
            name: "Sample".to_owned(),
            id: "Sample.App".to_owned(),
        };
        scene.put(Ok(vec![app]));
        let list = std::thread::spawn(move || installed.list());
        let list = list.join().unwrap().unwrap();
        assert_eq!(Catalog::new(list).len(), 1);
        assert_eq!(scene.lists(), 2);
    }

    #[test]
    fn a_list_that_fails_says_so() {
        let scene = FakeInstalled::new();
        scene.put(Err(Unlisted(-2_147_467_259)));
        let failure = scene.list().unwrap_err();
        for lang in Lang::ALL {
            let sentence = failure.sentence(lang);
            assert!(sentence.ends_with("(0x80004005)"), "{sentence}");
        }
    }
}
