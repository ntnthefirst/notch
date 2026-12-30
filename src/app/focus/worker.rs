//! The thread for what can take a while: talking to monitors, listing and
//! opening apps, asking Explorer what is selected.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};

use super::Wake;
use crate::opener::{NotOpened, Opener};
use crate::smart::front::{Front, Unread, WindowId};
use crate::system::brightness::{Percent, Screen};
use crate::system::dimmer::Dimmer;
use crate::system::installed::{Installed, Unlisted};
use crate::system::launcher::App;
use crate::theme::system::QUICK_FILES_MAX;

pub(super) enum Job {
    Screens { reconnect: bool },
    Dim { screen: usize, percent: Percent },
    Apps,
    Open(String),
    Selected(WindowId),
}

pub(super) enum Done {
    Screens { screens: Vec<Screen>, refused: bool },
    Apps(Result<Vec<App>, Unlisted>),
    Opened(Result<(), NotOpened>),
    Selected(WindowId, Result<Vec<PathBuf>, Unread>),
}

struct Tools {
    dimmer: Box<dyn Dimmer>,
    installed: Arc<dyn Installed>,
    opener: Arc<dyn Opener>,
    front: Arc<dyn Front>,
}

impl Tools {
    fn carry_out(&mut self, job: Job) -> Done {
        match job {
            Job::Screens { reconnect } => {
                if reconnect {
                    self.dimmer.reconnect();
                } else {
                    self.dimmer.refresh();
                }
                let screens = self.dimmer.screens();
                Done::Screens {
                    screens,
                    refused: false,
                }
            }
            Job::Dim { screen, percent } => {
                let refused = self.dimmer.set(screen, percent).is_err();
                let screens = self.dimmer.screens();
                Done::Screens { screens, refused }
            }
            Job::Apps => Done::Apps(self.installed.list()),
            Job::Open(id) => Done::Opened(self.opener.app(&id)),
            Job::Selected(window) => {
                let selected = self.front.selected_files(window, QUICK_FILES_MAX);
                Done::Selected(window, selected)
            }
        }
    }
}

/// Of the places a slider passed while the worker was busy, only the last
/// matters.
fn superseded(job: &Job, later: &VecDeque<Job>) -> bool {
    let Job::Dim { screen, .. } = job else {
        return false;
    };
    later
        .iter()
        .any(|next| matches!(next, Job::Dim { screen: other, .. } if other == screen))
}

fn run(mut tools: Tools, jobs: &Receiver<Job>, done: &Sender<Option<Done>>, wake: &Wake) {
    let mut waiting = VecDeque::new();
    loop {
        if waiting.is_empty() {
            let Ok(job) = jobs.recv() else { return };
            waiting.push_back(job);
        }
        waiting.extend(jobs.try_iter());
        let Some(job) = waiting.pop_front() else {
            continue;
        };
        // A job that is skipped is answered all the same, so it is counted.
        let answer = (!superseded(&job, &waiting)).then(|| tools.carry_out(job));
        if done.send(answer).is_err() {
            return;
        }
        wake();
    }
}

pub(super) struct Worker {
    jobs: Option<Sender<Job>>,
    done: Receiver<Option<Done>>,
    thread: Option<JoinHandle<()>>,
    /// Jobs not answered yet, and how many of them set a brightness.
    asked: VecDeque<bool>,
}

impl Worker {
    /// Without a thread, which Windows can refuse, nothing is answered.
    pub(super) fn start(
        dimmer: Box<dyn Dimmer>,
        installed: Arc<dyn Installed>,
        opener: Arc<dyn Opener>,
        front: &Arc<dyn Front>,
        wake: Wake,
    ) -> Self {
        let (jobs, taken) = channel();
        let (answers, done) = channel();
        let tools = Tools {
            dimmer,
            installed,
            opener,
            front: Arc::clone(front),
        };
        let thread = thread::Builder::new()
            .name("system".to_owned())
            .spawn(move || run(tools, &taken, &answers, &wake))
            .ok();
        Self {
            jobs: thread.is_some().then_some(jobs),
            done,
            thread,
            asked: VecDeque::new(),
        }
    }

    pub(super) fn send(&mut self, job: Job) {
        let dims = matches!(job, Job::Dim { .. });
        if self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok())
        {
            self.asked.push_back(dims);
        }
    }

    /// Whether a brightness is still on its way to a screen.
    pub(super) fn dimming(&self) -> bool {
        self.asked.contains(&true)
    }

    /// The next answer that has arrived.
    pub(super) fn next(&mut self) -> Option<Done> {
        while let Ok(answer) = self.done.try_recv() {
            self.asked.pop_front();
            if answer.is_some() {
                return answer;
            }
        }
        None
    }

    /// The next answer, waited for, while any is due.
    #[cfg(test)]
    pub(super) fn wait(&mut self) -> Option<Done> {
        let patience = std::time::Duration::from_secs(5);
        while !self.asked.is_empty() {
            let answer = self.done.recv_timeout(patience).ok()?;
            self.asked.pop_front();
            if answer.is_some() {
                return answer;
            }
        }
        None
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // With the sender gone the thread finds its channel closed.
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            // A worker that panicked has nothing left to give back.
            let _ = thread.join();
        }
    }
}
