//! The thread behind the calendars: it reads and writes the files, and
//! works out the agendas. The window never waits for it.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};

use crate::accounts::saved::{self as files, Accounts};
use crate::accounts::shelf::{Item, Shelf};
use crate::calendar::agenda::Plan;
use crate::calendar::date::{Date, Timestamp};
use crate::calendar::ical;
use crate::calendar::saved::{self, Links, Problem, SaveError, Saved};
use crate::calendar::store::Store;
use crate::calendar::zone::{NamedZones, Zones};
use crate::storage::{DataDir, Note};

/// The week the home page shows.
const WEEK: u32 = 7;
/// The days that are always worked out, from the Monday of last week:
/// enough for reminders, and for the calendar page to open on.
const NEAR_BEFORE: i64 = 7;
const NEAR: u32 = 56;
/// The months the calendar page can go through without waiting: before
/// the one it looks at, and in all.
const FAR_BEFORE: i32 = -6;
const FAR: i32 = 13;

/// What an agenda is worked out for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Request {
    pub(super) revision: u64,
    pub(super) today: Date,
    /// The day the calendar page looks at, while it is on screen.
    pub(super) look: Option<Date>,
    pub(super) zone: String,
}

/// The agendas the pages are lent.
#[derive(Debug)]
pub(super) struct Plans {
    pub(super) week: Plan,
    pub(super) near: Plan,
    pub(super) far: Option<Plan>,
}

impl Plans {
    fn build(store: &Arc<Store>, zones: &dyn Zones, request: &Request) -> Self {
        let plan = |first: Date, days: u32| {
            Plan::build(Arc::clone(store), zones, &request.zone, first, days)
        };
        let monday = request.today.week_start();
        let far = request.look.map(|look| {
            let first = look.first_of_month().add_months(FAR_BEFORE);
            let days = first.add_months(FAR).days_since(first);
            plan(first, u32::try_from(days).unwrap_or(NEAR))
        });
        Self {
            week: plan(monday, WEEK),
            near: plan(monday.add_days(-NEAR_BEFORE), NEAR),
            far,
        }
    }
}

pub(super) enum Job {
    Load,
    Plan(Arc<Store>, Request),
    /// Write the user's own events, and the list that holds the number
    /// the next one gets.
    Save(Arc<Store>, Links, Timestamp),
    /// Write only the list of calendars.
    SaveList(Arc<Store>, Links),
    /// Remove what was kept of a calendar.
    Forget(u32),
    SaveAccounts(Accounts),
    /// Write a calendar of an account, with the changes that wait.
    SaveShelf(u32, Arc<Shelf>),
    ForgetShelf(u32),
}

pub(super) enum Answer {
    Loaded(Box<Saved>, Online),
    Planned(Request, Box<Plans>),
    NotSaved(SaveError),
}

pub(super) struct Desk {
    /// `None` once the thread is to end.
    jobs: Option<Sender<Job>>,
    answers: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
}

impl Desk {
    pub(super) fn start(
        dir: DataDir,
        zones: Arc<dyn Zones + Send + Sync>,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> io::Result<Self> {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, answers) = channel::<Answer>();
        let work = move || {
            // Ends when the owner drops its end of either channel.
            for job in inbox {
                let Some(answer) = carry_out(job, &dir, &*zones) else {
                    continue;
                };
                if outbox.send(answer).is_err() {
                    break;
                }
                notify();
            }
        };
        let thread = thread::Builder::new()
            .name("calendar-desk".to_owned())
            .spawn(work)?;
        Ok(Self {
            jobs: Some(jobs),
            answers,
            thread: Some(thread),
        })
    }

    /// Hands over a job. `false` when the thread is gone.
    pub(super) fn send(&self, job: Job) -> bool {
        let jobs = self.jobs.as_ref();
        jobs.is_some_and(|jobs| jobs.send(job).is_ok())
    }

    /// What was done since the last call, without waiting.
    pub(super) fn take(&self) -> Vec<Answer> {
        self.answers.try_iter().collect()
    }

    /// Waits until every job has been done and the thread has ended.
    pub(super) fn finish(mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            // A thread that panicked has nothing more to do.
            let _ = thread.join();
        }
    }
}

fn carry_out(job: Job, dir: &DataDir, zones: &dyn Zones) -> Option<Answer> {
    match job {
        Job::Load => {
            let (saved, online) = load(dir);
            Some(Answer::Loaded(Box::new(saved), online))
        }
        Job::Plan(store, request) => {
            let plans = Plans::build(&store, zones, &request);
            Some(Answer::Planned(request, Box::new(plans)))
        }
        Job::Save(store, links, stamp) => saved::save_own(dir, &store, stamp)
            .map_err(SaveError::Storage)
            .and_then(|()| saved::save_list(dir, &store, &links))
            .err()
            .map(Answer::NotSaved),
        Job::SaveList(store, links) => saved::save_list(dir, &store, &links)
            .err()
            .map(Answer::NotSaved),
        Job::Forget(calendar) => {
            // A copy that stays behind is replaced by the next calendar
            // that gets this number.
            let _ = saved::forget_feed(dir, calendar);
            None
        }
        Job::SaveAccounts(accounts) => files::save(dir, &accounts).err().map(Answer::NotSaved),
        Job::SaveShelf(calendar, shelf) => files::save_shelf(dir, calendar, &shelf)
            .err()
            .map(|error| Answer::NotSaved(SaveError::Storage(error))),
        Job::ForgetShelf(calendar) => {
            let _ = files::forget_shelf(dir, calendar);
            None
        }
    }
}

/// The accounts as they are on disk, and their calendars that are on.
pub(super) struct Online {
    pub(super) accounts: Accounts,
    pub(super) shelves: BTreeMap<u32, Shelf>,
}

/// What is on disk, with what each calendar held the last time.
fn load(dir: &DataDir) -> (Saved, Online) {
    let mut saved = saved::load(dir);
    let calendars = saved.store.subscriptions().iter();
    let calendars: Vec<u32> = calendars.map(|calendar| calendar.id).collect();
    for calendar in calendars {
        if let Some(feed) = saved::load_feed(dir, calendar) {
            // The calendar was in the list a moment ago.
            let _ = saved.store.refresh(calendar, feed);
        }
    }
    let online = load_online(dir, &mut saved);
    (saved, online)
}

fn load_online(dir: &DataDir, saved: &mut Saved) -> Online {
    let (mut accounts, note) = files::load(dir);
    let mut notes = Vec::from_iter(note);
    let mut shelves = BTreeMap::new();
    for linked in accounts.all.iter_mut().flat_map(|all| &mut all.calendars) {
        let Some(id) = linked.calendar else {
            continue;
        };
        let (shelf, note) = files::load_shelf(dir, id);
        notes.extend(note);
        let shown = shelf.items.values().filter_map(Item::shown);
        let mut events = Vec::new();
        let mut zones = NamedZones::new();
        for feed in shown.filter_map(|data| ical::parse(data.as_bytes()).ok()) {
            events.extend(feed.events);
            zones.extend(feed.zones);
        }
        let known = saved.store.amend(id, &BTreeSet::new(), events, zones);
        if known.is_ok() {
            shelves.insert(id, shelf);
            continue;
        }
        // The list of calendars was lost: this one is off now, and what it
        // still had to send stays with the user.
        linked.calendar = None;
        for event in shelf.unsent() {
            let _ = saved.store.adopt(event);
        }
    }
    saved.problems.extend(notes.iter().map(|note| match note {
        Note::Damaged { .. } => Problem::Damaged,
        Note::Unreadable(_) => Problem::Unreadable,
    }));
    Online { accounts, shelves }
}
