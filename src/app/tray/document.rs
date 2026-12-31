//! What goes on outside the list: a file that did not open, converting,
//! and the PDF of the document that is open in Office.

use std::path::PathBuf;
use std::sync::Arc;

use super::{FILES_COME_FROM, Moment, News, TrayApp};
use crate::convert::plan::Target;
use crate::pages::Want;
use crate::pages::tray::model::View;
use crate::smart::counters::{Usage, Used};
use crate::smart::document::{NoDocument, Program};
use crate::strings::Text;

impl TrayApp {
    /// Says why a file did not open. The user may have asked for it on the
    /// small notch, where there is no room for that.
    pub(super) fn not_opened(&mut self, sentence: String) {
        self.problem = Some(sentence);
        self.calls_for_page = !self.wants.has(Want::Thumbnails);
    }

    /// Whether the page has something to say that the user waits for while
    /// it is not on screen.
    pub fn take_call_for_page(&mut self) -> bool {
        std::mem::take(&mut self.calls_for_page)
    }

    pub(super) fn convert(&mut self, target: Target, now: Moment) {
        let started = self
            .converting
            .start(target, self.lang, &self.children, &self.post);
        if started {
            let mut counters = self.counters.borrow_mut();
            counters.record(Usage::Format, FILES_COME_FROM, target.key(), now.unix_ms);
        }
    }

    /// The formats the user picked before, most used first.
    pub(super) fn formats_used(&self) -> Vec<Used> {
        let apps = self.counters.borrow().summary().into_iter();
        apps.flat_map(|app| app.formats).collect()
    }

    /// Shows that the conversion that runs comes first.
    pub(super) fn still_busy(&mut self) {
        self.view = View::Convert;
        self.problem = Some(Text::ConvertStillBusy.get(self.lang).to_owned());
    }

    /// Makes a PDF of the document that is open in `program`: asks the
    /// program for its file, and then converts that beside the original.
    pub(super) fn save_open_document(&mut self, program: Program) {
        if self.converting.is_running() {
            self.still_busy();
            return;
        }
        self.view = View::Convert;
        let ticket = self.converting.wait_for_files();
        let (document, post) = (Arc::clone(&self.document), self.post.clone());
        self.worker
            .run(move || post.send(News::Document(ticket, document.find(program))));
    }

    /// The program has answered.
    pub(super) fn document(&mut self, ticket: u64, found: Result<PathBuf, NoDocument>) -> bool {
        // The user went on with other files in the meantime.
        if !self.converting.waits_for(ticket) {
            return false;
        }
        match found {
            Ok(file) => {
                let used = self.formats_used();
                self.converting
                    .look(vec![file], used, self.abilities, &self.worker, &self.post);
                self.converting.want(Target::DocumentPdf);
            }
            Err(why) => {
                self.converting.clear();
                self.view = View::Shelf;
                self.problem = Some(why.sentence(self.lang).to_owned());
            }
        }
        true
    }
}
