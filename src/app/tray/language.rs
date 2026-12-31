//! The language of the tray, and what names it as it is when something is
//! done: opening a file.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use super::{News, TrayApp};
use crate::strings::{Lang, Text};

impl TrayApp {
    /// Sentences, and files made from now on, are in `lang`. A conversion
    /// that runs and a page that is shared go on as they were started.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.phone.set_lang(lang);
    }

    /// Opens a file or folder. The program behind it can take its time, so
    /// this gets a thread of its own and nothing else waits for it.
    pub(super) fn open(&mut self, path: PathBuf) {
        let (opener, post) = (Arc::clone(&self.opener), self.post.clone());
        let thread = thread::Builder::new().name("notch-open".to_owned());
        let started = thread.spawn(move || {
            if let Err(failure) = opener.file(&path) {
                post.send(News::NotOpened(failure));
            }
        });
        if started.is_err() {
            self.problem = Some(Text::FileOpenFailed.get(self.lang).to_owned());
        }
    }
}
