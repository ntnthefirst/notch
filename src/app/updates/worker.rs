//! The thread that asks GitHub and fetches the new version. It does one
//! job and ends.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;

use super::Wake;
use crate::net::Fetcher;
use crate::updates::fetch::{self, Ready};
use crate::updates::release::Release;
use crate::updates::{Trouble, Version};

/// The name of the thread, for a debugger.
const THREAD: &str = "notch-updates";

pub(super) enum Job {
    Look,
    /// Fetch this version, which the user was shown, to stand beside
    /// `program`.
    Install {
        version: Version,
        program: PathBuf,
    },
}

/// What the thread tells.
pub(super) enum Told {
    Looked(Result<Release, Trouble>),
    /// This many percent of the new version is there.
    Fetched(u8),
    Brought(Result<Ready, Trouble>),
    /// The thread has ended. Always the last.
    Done,
}

/// What was told and not read yet.
#[derive(Default)]
pub(super) struct Letterbox(Mutex<Vec<Told>>);

impl Letterbox {
    pub(super) fn put(&self, told: Told) {
        let mut letters = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        letters.push(told);
    }

    pub(super) fn empty(&self) -> Vec<Told> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The app's end of the thread. Dropping it ends a download, and what came
/// of it so far is removed.
pub(super) struct Worker {
    stop: Arc<AtomicBool>,
}

impl Worker {
    pub(super) fn start(
        job: Job,
        network: Arc<dyn Fetcher + Send + Sync>,
        letters: &Arc<Letterbox>,
        wake: Wake,
    ) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let errand = Errand {
            network,
            letters: Arc::downgrade(letters),
            wake,
            stop: Arc::clone(&stop),
        };
        let thread = thread::Builder::new().name(THREAD.to_owned());
        thread.spawn(move || errand.run(job)).ok()?;
        Some(Self { stop })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What the thread works with.
struct Errand {
    network: Arc<dyn Fetcher + Send + Sync>,
    letters: Weak<Letterbox>,
    wake: Wake,
    stop: Arc<AtomicBool>,
}

impl Errand {
    fn run(self, job: Job) {
        // Looked at again before a download too: what was found may be
        // days old and withdrawn since.
        let found = fetch::look(&*self.network);
        let asset = found.as_ref().ok().map(|release| {
            let asset = release.program.clone();
            (release.version, asset)
        });
        self.tell(Told::Looked(found));
        if let (Job::Install { version, program }, Some((found, Some(asset)))) = (job, asset)
            // Another version than the user pressed the button for is shown
            // first.
            && found == version
        {
            let ready = self.bring(&program, &asset);
            self.tell(Told::Brought(ready));
        }
        self.tell(Told::Done);
    }

    fn bring(
        &self,
        program: &Path,
        asset: &crate::updates::release::Asset,
    ) -> Result<Ready, Trouble> {
        let mut shown = 0;
        fetch::bring(&*self.network, program, asset, &mut |so_far| {
            let percent = (so_far.saturating_mul(100) / asset.size.max(1)).min(100) as u8;
            if percent > shown {
                shown = percent;
                self.tell(Told::Fetched(percent));
            }
            !self.stop.load(Ordering::Relaxed)
        })
    }

    fn tell(&self, told: Told) {
        // Nobody is left to tell when the app is closing. What was brought
        // is dropped then, which removes its file.
        if let Some(letters) = self.letters.upgrade() {
            letters.put(told);
            (self.wake)();
        }
    }
}
