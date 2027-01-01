//! The calendars while the app runs: what is in them, kept on disk,
//! fetched and worked out away from the window, and lent to the pages.
//!
//! What the run loop has to do:
//!
//! - Make one with [`Calendars::start`]. Its `notify` is called on other
//!   threads whenever something is ready: have it wake the service window,
//!   and answer that wake with [`Calendars::tick`].
//! - Call [`Calendars::tick`] after such a wake, at the moment the last
//!   call gave, when the PC wakes up, when battery saving starts or ends,
//!   and when the pages start or stop wanting
//!   [`Want::Agenda`](crate::pages::Want::Agenda). When it says something
//!   changed, draw again.
//! - Hand every [`Effect::Calendar`](crate::pages::Effect::Calendar) to
//!   [`Calendars::take`], call `tick` and draw. It gives back the one wish
//!   that is not for the calendars: to show their settings.
//! - For each frame, [`Calendars::lend`] and fill `planner` and `calendar`
//!   of the models from what it gives.
//! - After each `tick`, show what [`Calendars::due`] gives and say what
//!   became of it with [`Calendars::shown`] or [`Calendars::snooze`].
//! - When the zone or the date order of Windows changes, call
//!   [`Calendars::move_to`]. At the end, [`Calendars::finish`].
//!
//! The links of the calendars are secrets. They come from the file that
//! holds them sealed, go to the thread that fetches, and are never lent,
//! logged or put in a sentence.

mod changes;
mod desk;
mod lend;
mod online;
mod settings;

#[cfg(test)]
mod tests;

pub use changes::Asked;
pub use lend::{DueReminder, Lent};
pub use online::{AccountAct, AccountEntry, AccountState, JoinState, LinkedEntry};

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;

use crate::calendar::clock::Clock;
use crate::calendar::date::{Date, Timestamp};
use crate::calendar::entry::DateOrder;
use crate::calendar::event::ZoneRef;
use crate::calendar::reminders::{self, Shown};
use crate::calendar::saved::{self, Links, Problem};
use crate::calendar::store::Store;
use crate::calendar::sync::{Failure, Feeds, Settled, Worker};
use crate::calendar::zone::Zones;
use crate::net::Fetcher;
use crate::pages::Wall;
use crate::pages::calendar::{Listed, Standing};
use crate::storage::DataDir;
use crate::strings::Lang;
use changes::Undo;
use desk::{Answer, Desk, Job, Plans, Request};
use online::Online;

/// Where the calendars live and what they reach the world through.
pub struct Parts {
    pub dir: DataDir,
    pub network: Arc<dyn Fetcher + Send + Sync>,
    pub zones: Arc<dyn Zones + Send + Sync>,
    /// The zone the user is in, by its name in the zone data.
    pub zone: String,
    pub order: DateOrder,
    pub lang: Lang,
    /// Called on other threads when there is something to pick up.
    pub notify: Arc<dyn Fn() + Send + Sync>,
}

/// What a tick came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ticked {
    /// Whether what is lent to the pages is not what it was.
    pub changed: bool,
    /// When to call [`Calendars::tick`] again, whatever happens before.
    pub wake: Option<Timestamp>,
}

pub struct Calendars {
    store: Arc<Store>,
    links: Links,
    /// Goes up with every change of the store, to tell a plan that is out
    /// of date.
    revision: u64,
    /// Whether the files have been read.
    is_loaded: bool,
    /// A file is there that could not be read. Nothing is written over it.
    is_locked: bool,
    zones: Arc<dyn Zones + Send + Sync>,
    zone: ZoneRef,
    zone_name: String,
    order: DateOrder,
    lang: Lang,
    desk: Desk,
    /// `None` when Windows would not give the thread that fetches.
    feeds: Option<Feeds>,
    /// The accounts and their calendars.
    online: Online,
    /// Why each calendar could not be refreshed the last time.
    failures: BTreeMap<u32, Failure>,
    listed: Vec<Listed>,
    plans: Option<Plans>,
    /// What the plans were asked for that are on their way.
    asked: Option<Request>,
    /// What the plans that are there were made for.
    planned: Option<Request>,
    /// The day the calendar page looks at.
    look: Date,
    undo: Option<Undo>,
    trouble: Option<(&'static str, Timestamp)>,
    reminders: Shown,
    /// The clock at the last tick.
    wall: Wall,
}

impl Calendars {
    /// Starts reading the calendars. Until that is done they are loading.
    pub fn start(parts: Parts, wall: Wall) -> io::Result<Self> {
        let Parts {
            dir,
            network,
            zones,
            zone,
            order,
            lang,
            notify,
        } = parts;
        let desk = Desk::start(dir.clone(), Arc::clone(&zones), Arc::clone(&notify))?;
        let online = Online::new(Arc::clone(&network), Arc::clone(&notify));
        let keep = move |calendar: u32, body: &[u8]| {
            // Without a copy the calendar is only fetched again next time.
            let _ = saved::save_feed(&dir, calendar, body);
        };
        let worker = Worker::start(Box::new(network), keep, move || notify());
        desk.send(Job::Load);
        Ok(Self {
            store: Arc::default(),
            links: Links::new(),
            revision: 0,
            is_loaded: false,
            is_locked: false,
            zones,
            zone: ZoneRef::Named(zone.clone()),
            zone_name: zone,
            order,
            lang,
            desk,
            feeds: worker.ok().map(Feeds::new),
            online,
            failures: BTreeMap::new(),
            listed: Vec::new(),
            plans: None,
            asked: None,
            planned: None,
            look: wall.local.date(),
            undo: None,
            trouble: None,
            reminders: Shown::new(),
            wall,
        })
    }

    /// Picks up what is ready, starts what is due, and says when to come
    /// back. `wanted` is whether a page on screen wants the agenda, and
    /// `saving` whether Windows saves the battery.
    pub fn tick(&mut self, wall: Wall, wanted: bool, saving: bool) -> Ticked {
        self.wall = wall;
        let now = wall.instant();
        let mut changed = false;
        for answer in self.desk.take() {
            changed |= self.answered(answer, now);
        }
        changed |= self.fetched(now);
        changed |= self.arrived(now);
        changed |= self.forget_notices(now);
        let today = wall.local.date();
        let mut wake = Vec::new();
        if let Some(feeds) = &mut self.feeds {
            wake.extend(feeds.run(now, saving));
        }
        self.hold();
        if self.is_loaded && !self.is_locked {
            wake.extend(self.online.run(now, today, saving));
        }
        self.list();
        if !wanted {
            // The page opens on today again.
            self.look = today;
        }
        self.plan(today, wanted);
        wake.extend(self.next_reminder(now));
        wake.extend(self.notices_end());
        let clock = Clock::new(&*self.zones, &self.zone_name);
        wake.push(clock.day_start(today.add_days(1)));
        Ticked {
            changed,
            wake: wake.into_iter().filter(|at| *at > now).min(),
        }
    }

    /// Sentences from now on are in `lang`.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    /// Windows has another zone or writes dates another way now.
    pub fn move_to(&mut self, zone: String, order: DateOrder) {
        self.zone = ZoneRef::Named(zone.clone());
        self.zone_name = zone;
        self.order = order;
    }

    /// Whether the calendars have been read and there is nothing in them:
    /// no event of the user and no calendar that was added.
    pub fn is_empty(&self) -> bool {
        self.is_loaded
            && self.store.own_events().is_empty()
            && self.store.subscriptions().is_empty()
    }

    /// Stops the threads. What was still to be saved is saved first. A
    /// feed that is on its way can take half a minute and is not waited
    /// for: its thread ends by itself when it has come, or with the app.
    pub fn finish(self) {
        self.desk.finish();
    }

    /// Takes in what the thread behind the desk did.
    fn answered(&mut self, answer: Answer, now: Timestamp) -> bool {
        match answer {
            Answer::Loaded(saved, online) => {
                self.is_loaded = true;
                self.is_locked = saved.problems.contains(&Problem::Unreadable);
                if let Some(problem) = saved.problems.first() {
                    self.tell(problem.sentence(self.lang), now);
                }
                self.store = Arc::new(saved.store);
                self.links = saved.links;
                self.online.fill(online);
                self.revision += 1;
                if let Some(feeds) = &mut self.feeds {
                    for (calendar, link) in self.links.iter() {
                        feeds.add(calendar, link.clone());
                    }
                }
            }
            Answer::Planned(request, plans) => {
                if self.asked.as_ref() == Some(&request) {
                    self.asked = None;
                }
                self.planned = Some(request);
                self.plans = Some(*plans);
                self.reminders.tidy(now);
            }
            Answer::NotSaved(error) => self.tell(error.sentence(self.lang), now),
        }
        true
    }

    /// Takes in the calendars that were fetched.
    fn fetched(&mut self, now: Timestamp) -> bool {
        let Some(feeds) = &mut self.feeds else {
            return false;
        };
        let reports = feeds.collect(Arc::make_mut(&mut self.store), now);
        for report in &reports {
            match report.settled {
                Settled::Updated => {
                    self.revision += 1;
                    self.failures.remove(&report.calendar);
                }
                Settled::Unchanged | Settled::Removed => {
                    self.failures.remove(&report.calendar);
                }
                Settled::Failed(failure) => {
                    self.failures.insert(report.calendar, failure);
                }
            }
        }
        !reports.is_empty()
    }

    /// Asks for new plans when those that are there no longer hold. One
    /// request at a time: what changes meanwhile is asked after it.
    fn plan(&mut self, today: Date, wanted: bool) {
        if !self.is_loaded || self.asked.is_some() {
            return;
        }
        let request = Request {
            revision: self.revision,
            today,
            look: wanted.then_some(self.look),
            zone: self.zone_name.clone(),
        };
        if self.planned.as_ref() == Some(&request) {
            return;
        }
        if self
            .desk
            .send(Job::Plan(Arc::clone(&self.store), request.clone()))
        {
            self.asked = Some(request);
        }
    }

    /// Brings the list of calendars up to date.
    fn list(&mut self) {
        let standing = |id: u32| {
            if let Some(failure) = self.failures.get(&id) {
                return Standing::Failed(*failure);
            }
            let feed = self.feeds.as_ref().and_then(|feeds| feeds.state(id));
            let state = feed.or_else(|| self.online.feed_of(id));
            let never = state.is_some_and(|state| state.busy && state.fetched.is_none());
            let store = self.store.subscriptions().iter();
            let empty = store
                .filter(|calendar| calendar.id == id)
                .all(|calendar| calendar.events.is_empty());
            if never && empty {
                Standing::Loading
            } else {
                Standing::Fresh
            }
        };
        let listed = self.store.subscriptions().iter().map(|calendar| Listed {
            id: calendar.id,
            name: calendar.name.clone(),
            colour: calendar.colour,
            standing: standing(calendar.id),
            writes: self.online.writes(calendar.id),
        });
        self.listed = listed.collect();
    }

    fn next_reminder(&self, now: Timestamp) -> Option<Timestamp> {
        let plans = self.plans.as_ref()?;
        reminders::read(&plans.near.agenda(), &self.reminders, now).wake
    }
}
