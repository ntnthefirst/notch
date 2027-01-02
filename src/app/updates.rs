//! Newer versions of Notch while the app runs: when to look, what came of
//! it, and the way from a press of the button to a program that is ready
//! to take over. Looking and fetching happen on a thread that is only
//! there for as long as that takes.
//!
//! Nothing here installs anything by itself: only
//! [`UpdateAct::Install`] does, which is a press of the button in the
//! settings.

mod worker;

use std::path::PathBuf;
use std::sync::Arc;

use worker::{Job, Letterbox, Told, Worker};

use crate::calendar::date::{DateTime, Timestamp};
use crate::net::Fetcher;
use crate::storage::DataDir;
use crate::updates::place::Placed;
use crate::updates::record::{Newer, Record};
use crate::updates::release::Release;
use crate::updates::{OWN, Trouble, schedule};

/// Tells the owner, from any thread, that there is news.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What is going on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Idle,
    Looking,
    /// The new version comes in; this many percent of it is there.
    Fetching(u8),
    /// The new version stands in the place of this one, and takes over.
    Restarting,
}

/// How it all stands, for the settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateView {
    pub stage: Stage,
    pub newer: Option<Newer>,
    /// Why the last thing that was tried did not work out.
    pub trouble: Option<Trouble>,
    /// When GitHub last had an answer, and what day it is now.
    pub looked: Option<Looked>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looked {
    pub at: DateTime,
    pub today: bool,
}

/// What the user can ask for, with a button in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateAct {
    Look,
    Install,
}

pub struct UpdatesApp {
    data: DataDir,
    network: Arc<dyn Fetcher + Send + Sync>,
    /// Where this program stands. `None` when Windows would not say.
    program: Option<PathBuf>,
    record: Record,
    stage: Stage,
    trouble: Option<Trouble>,
    /// When the app started, on the clock on the wall.
    started: u64,
    letters: Arc<Letterbox>,
    worker: Option<Worker>,
    wake: Wake,
}

impl UpdatesApp {
    pub fn start(
        data: DataDir,
        network: Arc<dyn Fetcher + Send + Sync>,
        program: Option<PathBuf>,
        wake: Wake,
        now: u64,
    ) -> Self {
        Self {
            record: Record::load(&data),
            trouble: None,
            data,
            network,
            program,
            stage: Stage::Idle,
            started: now,
            letters: Arc::default(),
            worker: None,
            wake,
        }
    }

    pub const fn stage(&self) -> Stage {
        self.stage
    }

    pub const fn program(&self) -> Option<&PathBuf> {
        self.program.as_ref()
    }

    pub const fn has_newer(&self) -> bool {
        self.record.newer.is_some()
    }

    /// `local` gives the time on the clock on the wall for a moment.
    pub fn view(&self, now: DateTime, local: impl Fn(Timestamp) -> DateTime) -> UpdateView {
        let looked = self.record.looked.map(|ms| {
            let seconds = i64::try_from(ms / 1_000).unwrap_or_default();
            let at = local(Timestamp::from_unix_seconds(seconds));
            Looked {
                at,
                today: at.date() == now.date(),
            }
        });
        UpdateView {
            stage: self.stage,
            newer: self.record.newer.clone(),
            trouble: self.trouble.or_else(|| self.came_back()),
            looked,
        }
    }

    /// What the last update came to, when that was nothing. It stays until
    /// the user does something about it.
    fn came_back(&self) -> Option<Trouble> {
        let misplaced = self.record.misplaced.then_some(Trouble::Misplaced);
        misplaced.or_else(|| self.record.fell_back.map(Trouble::FellBack))
    }

    /// When to look without being asked, on the clock on the wall.
    pub fn next_look(&self, now: u64) -> Option<u64> {
        (self.stage == Stage::Idle).then(|| schedule::next(&self.record, self.started, now))
    }

    /// Looks whether there is a newer version, when the time for that has
    /// come.
    pub fn look(&mut self, now: u64) {
        if self.stage == Stage::Idle {
            self.begin(Job::Look, Stage::Looking, now);
        }
    }

    /// Does what the user asked for. Nothing while something goes on.
    pub fn act(&mut self, act: UpdateAct, now: u64) {
        if self.stage != Stage::Idle {
            return;
        }
        if self.came_back().is_some() {
            self.record.fell_back = None;
            self.record.misplaced = false;
            self.record.save(&self.data);
        }
        match act {
            UpdateAct::Look => self.look(now),
            UpdateAct::Install => self.install(now),
        }
    }

    /// Fetches the version that the user was shown and has it ready.
    fn install(&mut self, now: u64) {
        let Some(newer) = self.record.newer.as_ref().filter(|newer| newer.installable) else {
            return;
        };
        let Some(program) = self.program.clone() else {
            return;
        };
        let job = Job::Install {
            version: newer.version,
            program,
        };
        self.begin(job, Stage::Fetching(0), now);
    }

    fn begin(&mut self, job: Job, stage: Stage, now: u64) {
        self.trouble = None;
        let network = Arc::clone(&self.network);
        let wake = Arc::clone(&self.wake);
        self.worker = Worker::start(job, network, &self.letters, wake);
        if self.worker.is_some() {
            self.stage = stage;
        } else {
            self.failed(Trouble::Offline, now);
        }
    }

    /// Takes in what the thread told. Says whether something changed, and
    /// hands over the new version once that stands in its place.
    pub fn take_in(&mut self, now: u64) -> (bool, Option<Placed>) {
        let mut placed = None;
        let letters = self.letters.empty();
        let fresh = !letters.is_empty();
        for told in letters {
            match told {
                Told::Looked(Ok(release)) => self.answered(release, now),
                Told::Looked(Err(Trouble::NoRelease)) => self.nothing_there(now),
                Told::Looked(Err(trouble)) => self.failed(trouble, now),
                Told::Fetched(percent) => self.stage = Stage::Fetching(percent),
                Told::Brought(result) => match result.and_then(|ready| ready.place()) {
                    Ok(new) => {
                        // From here on, and not only once the thread has
                        // ended: that is told later, maybe on its own.
                        self.stage = Stage::Restarting;
                        placed = Some(new);
                    }
                    Err(trouble) => self.trouble = Some(trouble),
                },
                Told::Done => self.rest(),
            }
        }
        (fresh, placed)
    }

    /// The thread has ended. What it brought may be about to take over.
    fn rest(&mut self) {
        self.worker = None;
        if self.stage != Stage::Restarting {
            self.stage = Stage::Idle;
        }
    }

    fn answered(&mut self, release: Release, now: u64) {
        let is_newer = release.version > OWN;
        self.record.newer = is_newer.then(|| Newer {
            version: release.version,
            installable: release.program.is_some(),
            notes: release.notes,
        });
        self.record.looked = Some(now);
        self.tried(now, 0);
    }

    /// GitHub answered that there is no release. That is no failure to try
    /// again soon, and what was known before no longer holds.
    fn nothing_there(&mut self, now: u64) {
        self.trouble = Some(Trouble::NoRelease);
        self.record.newer = None;
        self.tried(now, 0);
    }

    fn failed(&mut self, trouble: Trouble, now: u64) {
        self.trouble = Some(trouble);
        self.tried(now, self.record.failures.saturating_add(1));
    }

    fn tried(&mut self, now: u64, failures: u32) {
        self.record.tried = Some(now);
        self.record.failures = failures;
        self.record.save(&self.data);
    }
}

#[cfg(test)]
mod tests;
