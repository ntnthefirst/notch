//! Keeps the notifications coming, on a thread of its own.
//!
//! The thread sleeps until Windows reports a change, the host asks for a
//! fresh list or says how closely it wants them followed, or it is time
//! for a look of its own (see [`super::watch`]). Every look that finds
//! something different is passed on. Where the notifications come from is
//! behind [`Source`] and the time is handed to every round, so all of
//! this runs in tests without Windows and without waiting.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::item::Notification;
use super::watch::{Access, Demand, ListenError, Watch, due_in_ms};

#[cfg(test)]
mod pace_tests;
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
    fn subscribe(&self, on_change: Box<dyn Fn() + Send + Sync>) -> Option<Self::Subscription>;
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
    demand: Demand,
    /// When the last look was, on the clock of whoever calls the rounds.
    looked_at_ms: Option<u64>,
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
    pub fn new(source: S, demand: Demand, on_change: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            subscription: None,
            source,
            on_change: Arc::new(on_change),
            watch: Watch::new(false),
            demand,
            looked_at_ms: None,
            subscribing_tried: false,
            access: None,
            digest: None,
            failed: false,
        }
    }

    /// How closely the notifications are followed from the next round on.
    pub const fn set_demand(&mut self, demand: Demand) {
        self.demand = demand;
    }

    /// Does what is due at `now_ms`, a time in milliseconds on any clock
    /// that only goes forward. A report or a refresh is a reason to look
    /// at once; without one, a look only happens when its time has come,
    /// so a round that was woken for something else costs no look.
    pub fn round(&mut self, wake: Wake, now_ms: u64) -> Round {
        if wake.event {
            self.watch.on_event();
        }
        let access = self.source.access();
        let mut updates = Vec::new();
        if self.access != Some(access) {
            self.access = Some(access);
            updates.push(Update::Access(access));
        }
        if access != Access::Allowed || self.demand == Demand::Off {
            // Start over when reading is allowed and wanted again. That
            // also asks for the change reports anew, which Windows may
            // have come to give by then.
            self.subscription = None;
            self.subscribing_tried = false;
            self.watch = Watch::new(false);
            self.digest = None;
            self.looked_at_ms = None;
            return Round {
                updates,
                wait_ms: None,
            };
        }
        self.subscribe_once();
        if wake.event || wake.refresh || self.due_in_ms(now_ms) == Some(0) {
            self.look(wake, &mut updates);
            self.looked_at_ms = Some(now_ms);
        }
        Round {
            updates,
            // Asked again: the look may have changed the pace.
            wait_ms: self.due_in_ms(now_ms),
        }
    }

    /// How long until the next look of its own. `None` means never.
    fn due_in_ms(&self, now_ms: u64) -> Option<u64> {
        let every_ms = self.watch.next_look_in_ms(Access::Allowed, self.demand)?;
        Some(due_in_ms(every_ms, self.looked_at_ms, now_ms))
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
    Demand(Demand),
    Stop,
}

/// Why the thread stopped sleeping. Nothing set means its time had come.
#[derive(Default)]
struct Woken {
    wake: Wake,
    /// What the host last said about how closely to follow.
    demand: Option<Demand>,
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

    /// Says how closely the notifications have to be followed from now
    /// on: whenever the user switches them on or off, the panel opens or
    /// hides, or a call appears or goes. A look that is overdue at the new
    /// pace happens at once.
    pub fn set_demand(&self, demand: Demand) {
        // A thread that is gone follows nothing.
        let _ = self.signals.send(Signal::Demand(demand));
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
/// it too, so it should only hand the update over and return. `demand`
/// holds until [`Watcher::set_demand`] says otherwise.
pub fn spawn<S, O, U>(open: O, demand: Demand, on_update: U) -> io::Result<Watcher>
where
    S: Source,
    O: FnOnce() -> Result<S, ListenError> + Send + 'static,
    U: FnMut(Update) + Send + 'static,
{
    let (signals, inbox) = mpsc::channel();
    let events = signals.clone();
    let thread = thread::Builder::new()
        .name("notifications".to_owned())
        .spawn(move || run(open, demand, on_update, &inbox, events))?;
    Ok(Watcher {
        signals,
        thread: Some(thread),
    })
}

fn run<S, O, U>(
    open: O,
    demand: Demand,
    mut on_update: U,
    inbox: &Receiver<Signal>,
    events: Sender<Signal>,
) where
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
    let mut pump = Pump::new(source, demand, move || {
        let wake = Wake {
            event: true,
            refresh: false,
        };
        // Reports that come after the thread stopped go nowhere.
        let _ = events.send(Signal::Wake(wake));
    });
    // The clock of the rounds: the time since the thread started.
    let started = Instant::now();
    let mut next = Some(Woken::default());
    while let Some(woken) = next {
        if let Some(demand) = woken.demand {
            pump.set_demand(demand);
        }
        let now_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let round = pump.round(woken.wake, now_ms);
        round.updates.into_iter().for_each(&mut on_update);
        next = sleep(inbox, round.wait_ms);
    }
}

/// Sleeps until there is a reason for another round. `None` means stop.
fn sleep(inbox: &Receiver<Signal>, wait_ms: Option<u64>) -> Option<Woken> {
    let mut signal = match wait_ms {
        Some(ms) => match inbox.recv_timeout(Duration::from_millis(ms)) {
            Ok(signal) => signal,
            Err(RecvTimeoutError::Timeout) => return Some(Woken::default()),
            Err(RecvTimeoutError::Disconnected) => return None,
        },
        None => inbox.recv().ok()?,
    };
    // A burst of reports is one reason to look, not many, and of several
    // things the host said the last one stands.
    let mut woken = Woken::default();
    loop {
        match signal {
            Signal::Wake(more) => {
                woken.wake.event |= more.event;
                woken.wake.refresh |= more.refresh;
            }
            Signal::Demand(demand) => woken.demand = Some(demand),
            Signal::Stop => return None,
        }
        signal = match inbox.try_recv() {
            Ok(signal) => signal,
            Err(_) => return Some(woken),
        };
    }
}
