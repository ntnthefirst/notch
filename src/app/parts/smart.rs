//! What the notch learns by itself: the counters of habits, which page is
//! used while which app is in front. Only names are kept, in a file of the
//! data folder, and the settings show and clear them.
//!
//! Nothing runs here: the app in front is asked when the panel opens, and
//! the file is written when the panel has left and when the app ends.
//!
//! The offers of `src/smart` are not made: the small notch has no drawing
//! for them yet.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::{Part, Start, With};
use crate::smart::counters::{AppUsage, Counters, Usage};
use crate::smart::front::Front;
use crate::storage::DataDir;

/// Where the counters are kept.
const FILE: &str = "habits.txt";

pub struct Tools {
    pub front: Arc<dyn Front>,
}

pub struct Smart {
    front: Arc<dyn Front>,
    data: DataDir,
    counters: Rc<RefCell<Counters>>,
    /// What the file holds.
    saved: Counters,
    /// The app that was in front when the panel opened, until the page
    /// that was used has been counted.
    from: Option<String>,
}

impl Smart {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        // A damaged file is set aside by the load, and counting begins
        // anew.
        let parse = |bytes: &[u8]| Counters::import(std::str::from_utf8(bytes).ok()?).ok();
        let counters: Counters = start.data.load(FILE, parse).value;
        Self {
            front: tools.front,
            data: start.data.clone(),
            saved: counters.clone(),
            counters: Rc::new(RefCell::new(counters)),
            from: None,
        }
    }

    /// The counters, for a part that adds to them. What it adds is kept
    /// with the rest.
    pub fn counters(&self) -> Rc<RefCell<Counters>> {
        Rc::clone(&self.counters)
    }

    /// What was learned, for the settings to show.
    pub fn summary(&self, now_ms: u64) -> Vec<AppUsage> {
        let mut counters = self.counters.borrow_mut();
        counters.decay(now_ms);
        counters.summary()
    }

    /// Forgets everything, on the disk too.
    pub fn reset(&mut self) {
        self.counters.borrow_mut().reset();
        self.save();
    }

    /// Counts the page the user leaves the panel on.
    fn count(&mut self, with: &With<'_>) {
        let (Some(app), Some(page)) = (self.from.take(), with.host.current()) else {
            return;
        };
        let mut counters = self.counters.borrow_mut();
        counters.record(Usage::Page, &app, page.code(), with.now.wall.unix_ms);
    }

    fn save(&mut self) {
        let counters = self.counters.borrow();
        if *counters == self.saved {
            return;
        }
        // Counters that cannot be written are tried again later, and are
        // no loss worth a sentence.
        if self.data.write(FILE, counters.export().as_bytes()).is_ok() {
            self.saved = counters.clone();
        }
    }
}

impl Part for Smart {
    fn opening(&mut self, _: &mut With<'_>) {
        self.from = self.front.current().map(|front| front.process);
    }

    fn closing(&mut self, with: &mut With<'_>) {
        self.count(with);
    }

    fn hidden(&mut self, with: &mut With<'_>) {
        self.count(with);
        self.save();
    }

    fn close(&mut self) {
        self.save();
    }
}
