//! Keeps the notifications coming, on a thread of its own.
//!
//! The thread sleeps until Windows reports a change, the host asks for a
//! fresh list, or it is time for a look of its own (see
//! [`super::watch`]). Every look that finds something different is passed
//! on. Where the notifications come from is behind [`Source`], so all of
//! this runs in tests without Windows.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::item::Notification;
use super::watch::{Access, ListenError, Watch};

#[cfg(test)]
mod tests;

/// Where notifications come from.
pub trait Source {
    /// Keeps the change reports coming for as long as it lives.
    type Subscription;

    /// What the user decided. Must never ask.
    fn access(&self) -> Access;

    /// The notifications Windows holds now.
    fn fetch(&self) -> Result<Vec<Notification>, ListenError>;

    /// Asks to be told of every change. `None` when Windows refuses.
    fn subscribe(&self, on_change: Box<dyn Fn() + Send>) -> Option<Self::Subscription>;
}

/// Something the host should know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    /// The first answer about access, and every change of it.
    Access(Access),
    /// The notifications as they are now.
    Notifications(Vec<Notification>),
    /// Reading failed. Told once, until a later look works again.
    Failed(ListenError),
}

/// Why a look happens. Neither set means the time for a look had come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wake {
    /// Windows reported a change.
    pub event: bool,
    /// The host wants the list again, changed or not.
    pub refresh: bool,
}

/// What a look brought, and how long to sleep before the next one.
#[derive(Debug, PartialEq, Eq)]
pub struct Round {
    pub updates: Vec<Update>,
    /// `None`: sleep until woken.
    pub wait_ms: Option<u64>,
}

/// Looks at a source, one round at a time.
pub struct Pump<S: Source> {
    // Before the source: fields are dropped in this order, and a
    // subscription must not outlive the source that gave it.
    subscription: Option<S::Subscription>,
    source: S,
    on_change: Arc<dyn Fn() + Send + Sync>,
    watch: Watch,
    subscribing_tried: bool,
    access: Option<Access>,
    /// A digest of the last list, to tell whether the next one differs
    /// without keeping a second copy of what the notifications say.
    digest: Option<u64>,
    failed: bool,
}

impl<S: Source> Pump<S> {
    /// `on_change` is called, from any thread, when the source reports a
    /// change. It should lead to another [`Pump::round`].
    pub fn new(source: S, on_change: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            subscription: None,
            source,
            on_change: Arc::new(on_change),
            watch: Watch::new(false),
            subscribing_tried: false,
            access: None,
            digest: None,
            failed: false,
        }
    }

    pub fn round(&mut self, wake: Wake) -> Round {
        if wake.event {
            self.watch.on_event();
        }
        let access = self.source.access();
        let mut updates = Vec::new();
        if self.access != Some(access) {
            self.access = Some(access);
            updates.push(Update::Access(access));
        }
        if access == Access::Allowed {
            self.subscribe_once();
            self.look(wake, &mut updates);
        } else {
            // Start over when access comes back.
            self.subscription = None;
            self.subscribing_tried = false;
            self.watch = Watch::new(false);
            self.digest = None;
        }
        Round {
            updates,
            wait_ms: self.watch.next_look_in_ms(access),
        }
    }

    fn subscribe_once(&mut self) {
        if self.subscribing_tried {
            return;
        }
        self.subscribing_tried = true;
        let on_change = Arc::clone(&self.on_change);
        self.subscription = self.source.subscribe(Box::new(move || on_change()));
        self.watch = Watch::new(self.subscription.is_some());
    }

    fn look(&mut self, wake: Wake, updates: &mut Vec<Update>) {
        match self.source.fetch() {
            Ok(list) => {
                let digest = digest(&list);
                let changed = self.digest != Some(digest);
                // The first list has nothing to differ from.
                self.watch.on_look(changed && self.digest.is_some());
                self.digest = Some(digest);
                self.failed = false;
                if changed || wake.refresh {
                    updates.push(Update::Notifications(list));
                }
            }
            Err(error) => {
                if !self.failed {
                    updates.push(Update::Failed(error));
                }
                self.failed = true;
            }
        }
    }
}

fn digest(list: &[Notification]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for note in list {
        note.id.hash(&mut hasher);
        note.arrived_unix_ms.hash(&mut hasher);
        note.app_id.hash(&mut hasher);
        note.title.as_str().hash(&mut hasher);
        note.body.as_str().hash(&mut hasher);
    }
    hasher.finish()
}

enum Signal {
    Wake(Wake),
    Stop,
}

/// The running thread. Dropping it stops the thread and waits for it.
pub struct Watcher {
    signals: Sender<Signal>,
    thread: Option<JoinHandle<()>>,
}

impl Watcher {
    /// Looks again now and passes the list on even when it is the same.
    /// For after the user answered the consent question, and for getting
    /// the words back after hide-content mode.
    pub fn refresh(&self) {
        let wake = Wake {
            event: false,
            refresh: true,
        };
        // A thread that is gone has nothing to refresh.
        let _ = self.signals.send(Signal::Wake(wake));
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.signals.send(Signal::Stop);
        if let Some(thread) = self.thread.take() {
            // A thread that panicked is gone just the same.
            let _ = thread.join();
        }
    }
}

/// Starts the thread. `open` runs on it and makes the source there, as a
/// source may be tied to the thread it was made on. `on_update` runs on
/// it too, so it should only hand the update over and return.
pub fn spawn<S, O, U>(open: O, on_update: U) -> io::Result<Watcher>
where
    S: Source,
    O: FnOnce() -> Result<S, ListenError> + Send + 'static,
    U: FnMut(Update) + Send + 'static,
{
    let (signals, inbox) = mpsc::channel();
    let events = signals.clone();
    let thread = thread::Builder::new()
        .name("notifications".to_owned())
        .spawn(move || run(open, on_update, &inbox, events))?;
    Ok(Watcher {
        signals,
        thread: Some(thread),
    })
}

fn run<S, O, U>(open: O, mut on_update: U, inbox: &Receiver<Signal>, events: Sender<Signal>)
where
    S: Source,
    O: FnOnce() -> Result<S, ListenError>,
    U: FnMut(Update),
{
    let source = match open() {
        Ok(source) => source,
        Err(error) => {
            on_update(Update::Failed(error));
            return;
        }
    };
    let mut pump = Pump::new(source, move || {
        let wake = Wake {
            event: true,
            refresh: false,
        };
        // Reports that come after the thread stopped go nowhere.
        let _ = events.send(Signal::Wake(wake));
    });
    let mut next = Some(Wake::default());
    while let Some(wake) = next {
        let round = pump.round(wake);
        round.updates.into_iter().for_each(&mut on_update);
        next = sleep(inbox, round.wait_ms);
    }
}

/// Sleeps until there is a reason to look again. `None` means stop.
fn sleep(inbox: &Receiver<Signal>, wait_ms: Option<u64>) -> Option<Wake> {
    let first = match wait_ms {
        Some(ms) => match inbox.recv_timeout(Duration::from_millis(ms)) {
            Ok(signal) => signal,
            Err(RecvTimeoutError::Timeout) => return Some(Wake::default()),
            Err(RecvTimeoutError::Disconnected) => return None,
        },
        None => inbox.recv().ok()?,
    };
    // A burst of reports is one reason to look, not many.
    let mut wake = Wake::default();
    let mut signal = Some(first);
    while let Some(Signal::Wake(more)) = signal {
        wake.event |= more.event;
        wake.refresh |= more.refresh;
        signal = match inbox.try_recv() {
            Ok(signal) => Some(signal),
            Err(_) => return Some(wake),
        };
    }
    None
}
