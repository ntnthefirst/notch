//! Watches a folder for finished downloads, on a thread of its own that
//! sleeps until Windows reports something.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use super::arrivals::Arrivals;
use crate::platform::event::Event;
use crate::platform::files::{Standing, standing, take_own};
use crate::platform::folder_watch::{FolderWatch, Waited};

/// The newest finished download that has not been taken yet.
#[derive(Clone, Default)]
pub struct Found(Arc<Mutex<Option<PathBuf>>>);

impl Found {
    fn put(&self, path: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    }

    pub fn take(&self) -> Option<PathBuf> {
        let mut found = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        found.take()
    }
}

/// A folder that is watched for as long as this lives.
pub struct Watch {
    stop: Arc<Event>,
    thread: Option<JoinHandle<()>>,
    found: Found,
}

impl Watch {
    /// Starts watching `folder` and calls `wake` for every finished
    /// download, from another thread. `None` when it cannot be watched, as
    /// when it is not there.
    pub fn start(folder: PathBuf, wake: impl Fn() + Send + 'static) -> Option<Self> {
        // Opened here: what happens from now on counts.
        let watch = FolderWatch::open(&folder).ok()?;
        let stop = Arc::new(Event::new().ok()?);
        let found = Found::default();
        let (stopped, tell) = (Arc::clone(&stop), found.clone());
        let thread = thread::Builder::new()
            .name("notch-downloads".to_owned())
            .spawn(move || {
                follow(watch, &folder, &stopped, |path| {
                    tell.put(path);
                    wake();
                });
            })
            .ok()?;
        Some(Self {
            stop,
            thread: Some(thread),
            found,
        })
    }

    /// The newest finished download since the last time this was asked.
    pub fn take(&self) -> Option<PathBuf> {
        self.found.take()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // Without the word to stop the thread would be waited for in vain.
        if self.stop.set().is_ok() {
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

/// Follows the folder until `stop` is set or the folder is gone.
fn follow(mut watch: FolderWatch, folder: &Path, stop: &Event, done: impl Fn(PathBuf)) {
    let begun = Instant::now();
    let now = || u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut arrivals = Arrivals::default();
    loop {
        // Without a file on its way there is no time: only Windows, or the
        // end, wakes this thread.
        let wait = arrivals.next_look().map(|at| at.saturating_sub(now()));
        let wait = wait.map(|ms| u32::try_from(ms).unwrap_or(u32::MAX - 1));
        match watch.wait(stop, wait) {
            Ok(Waited::Reports(reports)) => {
                let now = now();
                reports.iter().for_each(|one| arrivals.hear(one, now));
            }
            Ok(Waited::TimedOut) => {}
            Ok(Waited::Stopped) | Err(_) => return,
        }
        if let Some(name) = arrivals.look(now(), |name| look(&folder.join(name))) {
            done(folder.join(name));
        }
    }
}

/// How the file stands. One this app made is none of the downloads.
fn look(path: &Path) -> Standing {
    if take_own(path) {
        return Standing::Other;
    }
    standing(path)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use super::*;
    use crate::platform::files::rename_to_free_name;
    use crate::platform::scratch::Scratch;

    const PATIENCE: Duration = Duration::from_secs(20);
    /// Long enough for a file that is left alone to count.
    const QUIET: Duration = Duration::from_millis(1_500);

    fn start(folder: &Scratch) -> (Watch, Receiver<()>) {
        let (wake, woken) = channel();
        let watch = Watch::start(folder.path().to_path_buf(), move || {
            let _ = wake.send(());
        });
        (watch.unwrap(), woken)
    }

    #[test]
    fn a_partial_download_gives_nothing_until_it_is_done() {
        let folder = Scratch::new("downloads-partial");
        fs::write(folder.path().join("old.pdf"), "old").unwrap();
        let (watch, woken) = start(&folder);
        let part = folder.path().join("a.pdf.crdownload");
        fs::write(&part, "half").unwrap();
        fs::write(folder.path().join("old.pdf"), "changed").unwrap();
        fs::create_dir(folder.path().join("folder")).unwrap();
        assert!(woken.recv_timeout(QUIET).is_err());
        fs::rename(&part, folder.path().join("a.pdf")).unwrap();
        woken.recv_timeout(PATIENCE).unwrap();
        assert_eq!(watch.take(), Some(folder.path().join("a.pdf")));
        assert_eq!(watch.take(), None);
    }

    #[test]
    fn a_file_under_its_own_name_counts_once_it_is_closed() {
        let folder = Scratch::new("downloads-direct");
        let (watch, woken) = start(&folder);
        let path = folder.path().join("a.zip");
        let mut file = fs::File::create(&path).unwrap();
        file.write_all(b"half").unwrap();
        assert!(woken.recv_timeout(QUIET).is_err());
        drop(file);
        woken.recv_timeout(PATIENCE).unwrap();
        assert_eq!(watch.take(), Some(path));
    }

    #[test]
    fn a_file_of_this_app_is_no_download() {
        let folder = Scratch::new("downloads-own");
        let (watch, woken) = start(&folder);
        let part = folder.path().join("made.pdf.part");
        fs::write(&part, "made").unwrap();
        rename_to_free_name(&part, &folder.path().join("made.pdf")).unwrap();
        assert!(woken.recv_timeout(QUIET).is_err());
        assert_eq!(watch.take(), None);
    }

    #[test]
    fn a_folder_that_is_not_there_is_not_watched() {
        let folder = Scratch::new("downloads-none");
        assert!(Watch::start(folder.path().join("no"), || {}).is_none());
    }
}
