//! The icons of apps as Windows has them, made gray and kept ready.
//!
//! Asking the shell for an icon can take a while: a disk that sleeps, a
//! network share, an app list that is still being read. So it happens on a
//! thread of its own. A tile that asks for an icon gets what is there at
//! that moment, and is told to draw again when the icon has arrived.
//!
//! Where the pixels come from is behind [`Fetch`], so all of this runs in
//! tests without the shell.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use super::AppIdentity;
use super::cache::{Cache, Found};
use super::gray::{self, Picture};
use crate::notifications::launch;
use crate::platform::bitmap::Pixels;
use crate::theme::appicons as tokens;

/// Where the icon of an app is found.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// A name the shell can turn into an item: the full path of a program
    /// or a shortcut, or an app in the apps folder.
    Shell(String),
    /// The family name of a package. Its apps are looked up first.
    Family(String),
}

impl Source {
    /// Where to look for the icon of `app`, or `None` when what is known
    /// about the app cannot lead to an icon.
    pub fn of(app: &AppIdentity) -> Option<Self> {
        match app {
            AppIdentity::Program(path) | AppIdentity::Shortcut(path) => {
                full_path(path).map(|path| Self::Shell(path.to_owned()))
            }
            AppIdentity::AppId(id) => launch::shell_name(id).map(Self::Shell),
            AppIdentity::Family(family) => {
                let family = family.trim();
                let plain = !family.is_empty()
                    && family
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
                plain.then(|| Self::Family(family.to_owned()))
            }
        }
    }
}

/// The path when it says exactly which file is meant. A bare file name is
/// never searched for: the icon of some other program with the same name
/// would be worse than none.
fn full_path(path: &str) -> Option<&str> {
    let path = path.trim();
    let usable = Path::new(path).is_absolute()
        && !path.chars().any(|c| c.is_control() || c == '"')
        && !path.split(['\\', '/']).any(|step| step == "..");
    usable.then_some(path)
}

/// One icon that a tile needs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Wanted {
    pub source: Source,
    /// Width and height in pixels.
    pub side: u32,
}

/// Gets icons from wherever they are kept.
pub trait Fetch {
    /// The icon as Windows draws it, in colour. `None` when there is none.
    fn fetch(&mut self, wanted: &Wanted) -> Option<Picture>;
}

/// Makes the [`Fetch`] of a worker, on the thread of that worker: what it
/// needs from Windows belongs to one thread.
pub type MakeFetch = dyn Fn() -> Box<dyn Fetch> + Send + Sync;

/// What a tile gets when it asks for an icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Ready(Arc<Pixels>),
    /// Asked for. The owner is told when it is there.
    Loading,
    /// There is no icon, or no way to find one.
    Nothing,
}

struct Worker {
    requests: Sender<Wanted>,
    results: Receiver<(Wanted, Found)>,
    thread: JoinHandle<()>,
}

/// The icons of apps, loaded in the background and kept within bounds.
pub struct Icons {
    cache: Cache,
    /// Asked of the worker and not answered yet.
    pending: HashSet<Wanted>,
    worker: Option<Worker>,
    /// Threads of workers that were told to stop. Each ends after the icon
    /// it was busy with.
    stopping: Vec<JoinHandle<()>>,
    make_fetch: Arc<MakeFetch>,
    on_ready: Arc<dyn Fn() + Send + Sync>,
}

impl Icons {
    /// `on_ready` is called, on another thread, each time an icon that
    /// was asked for has been looked up. It should lead to the tiles being
    /// drawn again.
    pub fn new(make_fetch: Arc<MakeFetch>, on_ready: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            cache: Cache::new(tokens::CACHE_ICONS_MAX, tokens::CACHE_BYTES_MAX),
            pending: HashSet::new(),
            worker: None,
            stopping: Vec::new(),
            make_fetch,
            on_ready: Arc::new(on_ready),
        }
    }

    /// The icon, when it is ready. Otherwise it is asked for, once.
    pub fn get(&mut self, wanted: &Wanted) -> Answer {
        self.take_results();
        match self.cache.get(wanted) {
            Some(Found::Icon(picture)) => return Answer::Ready(picture),
            Some(Found::Nothing) => return Answer::Nothing,
            None => {}
        }
        if self.pending.contains(wanted) {
            return Answer::Loading;
        }
        if self.pending.len() >= tokens::PENDING_MAX || !self.ask(wanted) {
            // Not asked for. The next time the tile is drawn it asks again.
            return Answer::Nothing;
        }
        self.pending.insert(wanted.clone());
        Answer::Loading
    }

    /// How many icons are kept, and how many bytes of pixels they hold.
    pub fn kept(&self) -> (usize, usize) {
        (self.cache.len(), self.cache.bytes())
    }

    /// Lets go of every icon and of the thread that loads them. For when
    /// the panel hides. Whatever is asked for afterwards starts afresh.
    pub fn release(&mut self) {
        self.cache.clear();
        self.pending.clear();
        if let Some(worker) = self.worker.take() {
            // Without the sender the thread ends as soon as it is done
            // with the icon in hand. Waiting for that here could hold up
            // the caller, so it is collected later.
            self.stopping.push(worker.thread);
        }
        self.collect_stopped(false);
    }

    /// Moves what the worker has found into the cache.
    fn take_results(&mut self) {
        let Some(worker) = &self.worker else {
            return;
        };
        for (wanted, found) in worker.results.try_iter() {
            self.pending.remove(&wanted);
            self.cache.put(wanted, found);
        }
    }

    /// Hands `wanted` to the worker, starting one when there is none.
    /// `false` when no thread could be started.
    fn ask(&mut self, wanted: &Wanted) -> bool {
        if let Some(worker) = &self.worker {
            return worker.requests.send(wanted.clone()).is_ok();
        }
        self.collect_stopped(false);
        let Some(worker) = start(Arc::clone(&self.make_fetch), Arc::clone(&self.on_ready)) else {
            return false;
        };
        let asked = worker.requests.send(wanted.clone()).is_ok();
        self.worker = Some(worker);
        asked
    }

    /// Joins the threads that have ended; with `wait`, all of them.
    fn collect_stopped(&mut self, wait: bool) {
        let (ended, busy): (Vec<_>, Vec<_>) = self
            .stopping
            .drain(..)
            .partition(|thread| wait || thread.is_finished());
        self.stopping = busy;
        for thread in ended {
            // A worker that panicked has nothing left to give back.
            let _ = thread.join();
        }
    }
}

impl Drop for Icons {
    fn drop(&mut self) {
        self.release();
        // No thread outlives its owner. This waits for at most the one
        // icon each worker was busy with.
        self.collect_stopped(true);
    }
}

fn start(make_fetch: Arc<MakeFetch>, on_ready: Arc<dyn Fn() + Send + Sync>) -> Option<Worker> {
    let (requests, queue) = mpsc::channel::<Wanted>();
    let (found, results) = mpsc::channel();
    let work = move || {
        let mut fetch = make_fetch();
        for wanted in queue {
            let answer = prepare(fetch.fetch(&wanted));
            if found.send((wanted, answer)).is_err() {
                break;
            }
            on_ready();
        }
    };
    let thread = thread::Builder::new()
        .name("notch-app-icons".to_owned())
        .spawn(work)
        .ok()?;
    Some(Worker {
        requests,
        results,
        thread,
    })
}

/// What a tile draws for what the shell gave: the picture in gray, in
/// the form every picture of the panel is drawn from, or nothing when
/// there was no picture or an empty one.
pub fn prepare(fetched: Option<Picture>) -> Found {
    let Some(mut picture) = fetched.filter(|picture| !picture.is_blank()) else {
        return Found::Nothing;
    };
    gray::make_gray(&mut picture);
    Pixels::new(picture.width, picture.height, picture.bgra)
        .map_or(Found::Nothing, |pixels| Found::Icon(Arc::new(pixels)))
}

#[cfg(test)]
mod tests;
