//! One conversion at a time: from the files, through the choice, to what
//! was made of them.

use std::path::PathBuf;
use std::sync::Arc;

use super::worker::{Post, Worker};
use super::{Moment, News};
use crate::children::Children;
use crate::convert::job::{Job, Outcome};
use crate::convert::plan::{Abilities, Target, missing, targets};
use crate::convert::{engine, kind_of};
use crate::pages::tray::model::{Conversion, Finished, Note, Stage, name_of};
use crate::smart::counters::Used;
use crate::strings::{Lang, Text};
use crate::theme::smart::JOB_EXPIRY_MS;

/// How far it is.
enum Step {
    Looking,
    Choosing,
    Running { target: Target, job: Job, done: f32 },
    Done { made: Vec<PathBuf>, at_ms: u64 },
}

/// What a look at the files gave.
pub struct Choices {
    /// Which look it was.
    ticket: u64,
    targets: Vec<Target>,
    lacking: Option<Text>,
}

/// A conversion that ended while nobody was looking.
struct Unseen {
    at_ms: u64,
    name: String,
    files: usize,
    failed: bool,
}

pub(super) struct Converting {
    inputs: Vec<PathBuf>,
    targets: Vec<Target>,
    note: Option<Note>,
    step: Step,
    /// Counts the looks, so that the answer to an old one is recognised.
    looks: u64,
    /// What to make of the files at once, when they can become that.
    wanted: Option<Target>,
    unseen: Option<Unseen>,
}

impl Converting {
    pub(super) fn new() -> Self {
        Self {
            inputs: Vec::new(),
            targets: Vec::new(),
            note: None,
            step: Step::Choosing,
            looks: 0,
            wanted: None,
            unseen: None,
        }
    }

    pub(super) const fn is_running(&self) -> bool {
        matches!(self.step, Step::Running { .. })
    }

    /// Whether something ended that the user has not seen yet.
    pub(super) const fn is_unseen(&self) -> bool {
        self.unseen.is_some()
    }

    pub(super) fn seen(&mut self) {
        self.unseen = None;
    }

    /// Whether this is so long ago that nobody comes back for it.
    pub(super) const fn is_old(&self, now: Moment) -> bool {
        match self.step {
            Step::Done { at_ms, .. } => now.ms.saturating_sub(at_ms) > JOB_EXPIRY_MS,
            _ => false,
        }
    }

    pub(super) fn made(&self) -> &[PathBuf] {
        match &self.step {
            Step::Done { made, .. } => made,
            _ => &[],
        }
    }

    /// The files are still being looked up. Returns the number of the
    /// wait.
    pub(super) fn wait_for_files(&mut self) -> u64 {
        self.clear();
        self.step = Step::Looking;
        self.looks
    }

    /// Whether that wait is still going on.
    pub(super) const fn waits_for(&self, ticket: u64) -> bool {
        ticket == self.looks && matches!(self.step, Step::Looking)
    }

    /// Back to no files at all.
    pub(super) fn clear(&mut self) {
        self.looks += 1;
        self.inputs.clear();
        self.targets.clear();
        self.note = None;
        self.wanted = None;
        self.unseen = None;
        self.step = Step::Choosing;
    }

    /// Goes on with `target` as soon as the choices are there.
    pub(super) fn want(&mut self, target: Target) {
        self.wanted = Some(target);
    }

    /// What to start with now that there is a choice. Without that target
    /// among them the choice is the user's.
    pub(super) fn take_wanted(&mut self) -> Option<Target> {
        let chooses = matches!(self.step, Step::Choosing);
        let wanted = self.wanted.take_if(|_| chooses)?;
        self.targets.contains(&wanted).then_some(wanted)
    }

    /// New files to convert: finds out what they are and what they can
    /// become. `used` are the formats the user picked before.
    pub(super) fn look(
        &mut self,
        inputs: Vec<PathBuf>,
        used: Vec<Used>,
        abilities: fn() -> Abilities,
        worker: &Worker,
        post: &Post,
    ) {
        self.clear();
        self.inputs = inputs;
        self.step = Step::Looking;
        let (ticket, files, post) = (self.looks, self.inputs.clone(), post.clone());
        worker.run(move || {
            let kinds: Vec<_> = files.iter().map(|file| kind_of(file)).collect();
            let can = abilities();
            post.send(News::Choices(Choices {
                ticket,
                targets: targets(&kinds, &used, &can),
                lacking: missing(&kinds, &can),
            }));
        });
    }

    /// Returns whether the choices are the ones that are waited for.
    pub(super) fn choices(&mut self, choices: Choices) -> bool {
        if choices.ticket != self.looks || !matches!(self.step, Step::Looking) {
            return false;
        }
        self.targets = choices.targets;
        self.note = choices.lacking.map(Note::Lacking);
        self.step = Step::Choosing;
        true
    }

    /// Starts converting. Returns whether it did: a choice that is not
    /// there any more is no choice.
    pub(super) fn start(
        &mut self,
        target: Target,
        lang: Lang,
        children: &Arc<dyn Children>,
        post: &Post,
    ) -> bool {
        if !matches!(self.step, Step::Choosing) || !self.targets.contains(&target) {
            return false;
        }
        let engine = engine(target, self.inputs.clone(), lang, Arc::clone(children));
        let wake = post.wake();
        self.note = None;
        self.step = Step::Running {
            target,
            job: Job::start(engine, move || wake()),
            done: 0.0,
        };
        true
    }

    /// Asks the conversion to stop. It ends shortly after, with nothing
    /// half-made left behind.
    pub(super) fn cancel(&self) {
        if let Step::Running { job, .. } = &self.step {
            job.cancel();
        }
    }

    /// Looks how the conversion stands. Returns whether that is news, and
    /// whether it ended with something to show.
    pub(super) fn take_in(&mut self, now: Moment, worker: &Worker) -> (bool, bool) {
        let Step::Running { job, done, .. } = &mut self.step else {
            return (false, false);
        };
        let Some(outcome) = job.outcome() else {
            let moved = job.progress() > *done;
            *done = job.progress();
            return (moved, false);
        };
        let failed = matches!(outcome, Outcome::Failed(_));
        let next = match outcome {
            Outcome::Done(made) => Step::Done {
                made,
                at_ms: now.ms,
            },
            Outcome::Failed(reason) => {
                self.note = Some(Note::Failed(reason));
                Step::Choosing
            }
            Outcome::Cancelled => Step::Choosing,
        };
        let ended = failed || matches!(next, Step::Done { .. });
        if let Step::Running { job, .. } = std::mem::replace(&mut self.step, next) {
            // Its thread is about to end; that is not waited for here.
            worker.run(move || drop(job));
        }
        if ended {
            let files = if failed { &self.inputs } else { self.made() };
            let name = files.first().map(|file| name_of(file));
            self.unseen = Some(Unseen {
                at_ms: now.ms,
                name: name.unwrap_or_default(),
                files: files.len(),
                failed,
            });
        }
        (true, ended)
    }

    pub(super) fn lend(&self) -> Conversion<'_> {
        let stage = match &self.step {
            Step::Looking => Stage::Looking,
            Step::Choosing => Stage::Choosing {
                targets: &self.targets,
                note: self.note,
            },
            Step::Running { target, done, .. } => Stage::Running {
                target: *target,
                done: *done,
            },
            Step::Done { made, .. } => Stage::Done { made },
        };
        Conversion {
            inputs: &self.inputs,
            stage,
        }
    }

    pub(super) fn finished(&self) -> Option<Finished<'_>> {
        self.unseen.as_ref().map(|unseen| Finished {
            at_ms: unseen.at_ms,
            name: &unseen.name,
            files: unseen.files,
            failed: unseen.failed,
        })
    }
}
