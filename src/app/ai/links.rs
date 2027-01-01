//! Looking up, linking and unlinking, one job at a time on a thread of
//! its own: the settings of the tools are files, and files can be slow. The
//! address the tools are linked to lives here too.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use super::endpoint::Endpoint;
use super::{Setup, Wake};
use crate::ai::Tool;
use crate::ai::link::{self, Linked, Places};
use crate::mcp::http::Key;
use crate::pages::ai::{Change, Connected, LinkState, ToolLink};
use crate::strings::Text;

pub(super) enum Job {
    Look,
    Link(Tool),
    Unlink(Tool),
    /// Out with the old link, in with one to the address in use now.
    Relink(Tool),
    /// The user's switch for the address.
    Connect(bool),
    NewKey,
}

/// How the tools stand after a job, and what there is to say about it.
pub(super) struct Told {
    pub tools: Vec<ToolLink>,
    pub connection: Connected,
    pub key: Option<Key>,
    pub said: Option<Text>,
}

/// Every tool, before anything was looked up.
pub(super) fn unknown() -> Vec<ToolLink> {
    let tools = Tool::ALL.into_iter();
    tools
        .map(|tool| ToolLink {
            tool,
            state: None,
            route: None,
            busy: false,
            changes: Vec::new(),
        })
        .collect()
}

pub(super) struct Links {
    jobs: Option<Sender<Job>>,
    told: Receiver<Told>,
    worker: Option<JoinHandle<()>>,
}

impl Links {
    pub(super) fn new(setup: Setup, wake: Wake) -> Self {
        let (jobs, waiting) = mpsc::channel::<Job>();
        let (tell, told) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("ai-links".to_owned())
            .spawn(move || {
                // Before anything is asked: linked tools count on it.
                let endpoint = Endpoint::start(setup.gate.clone(), setup.records.clone());
                let mut hand = Hand { setup, endpoint };
                for job in waiting {
                    if tell.send(hand.work(job)).is_err() {
                        break;
                    }
                    wake();
                }
            });
        Self {
            jobs: Some(jobs),
            told,
            worker: worker.ok(),
        }
    }

    /// Hands a job to the thread. Until it is done no switch takes another
    /// change.
    /// Returns the sentence to show when the thread is not there to take
    /// it: it did not start, or it is gone.
    pub(super) fn ask(&self, job: Job, tools: &mut [ToolLink]) -> Option<Text> {
        let changes = !matches!(job, Job::Look);
        let sent = self.worker.is_some()
            && self
                .jobs
                .as_ref()
                .is_some_and(|jobs| jobs.send(job).is_ok());
        tools
            .iter_mut()
            .for_each(|tool| tool.busy = sent && (changes || tool.busy));
        (!sent).then_some(Text::AiLinksGone)
    }

    /// Ends the thread, as a fault in it would.
    #[cfg(all(test, feature = "dev"))]
    pub(super) fn end(&mut self) {
        self.jobs = None;
    }

    pub(super) fn told(&self) -> impl Iterator<Item = Told> + '_ {
        self.told.try_iter()
    }
}

impl Drop for Links {
    fn drop(&mut self) {
        // Closing the queue ends the thread after the job in hand.
        self.jobs = None;
        if let Some(worker) = self.worker.take() {
            // A thread that panicked has nothing left to wait for.
            let _ = worker.join();
        }
    }
}

/// What the thread works with.
struct Hand {
    setup: Setup,
    endpoint: Endpoint,
}

impl Hand {
    fn work(&mut self, job: Job) -> Told {
        let said = match job {
            Job::Look => None,
            Job::Link(tool) => Some(self.link(tool)),
            Job::Unlink(tool) => Some(self.unlink(tool)),
            Job::Relink(tool) => Some(self.relink(tool)),
            Job::Connect(on) => {
                let linked = link::any_address(&self.setup.records);
                self.endpoint.switch(on, linked)
            }
            Job::NewKey => Some(self.endpoint.change_key()),
        };
        let linked = link::any_address(&self.setup.records);
        self.endpoint.tidy(linked);
        Told {
            tools: Tool::ALL.into_iter().map(|tool| self.look(tool)).collect(),
            connection: self.endpoint.view(),
            key: self.endpoint.key(),
            said,
        }
    }

    fn link(&mut self, tool: Tool) -> Text {
        let Setup {
            roots,
            records,
            exe,
            ..
        } = &self.setup;
        if exe.as_os_str().is_empty() {
            return Text::AiLinkNotSaved;
        }
        let Some(places) = link::places(tool, roots) else {
            return Text::AiToolMissing;
        };
        // For a tool that is not there nothing has to listen.
        let address = if link::takes_address(tool) && places.installed() {
            match self.endpoint.for_link() {
                Ok(address) => Some(address),
                Err(problem) => return problem,
            }
        } else {
            None
        };
        let linked = link::link(tool, &places, exe, address.as_ref(), records, unix_now());
        match linked {
            Ok(linked) => linked.text(),
            Err(error) => error.text(),
        }
    }

    fn unlink(&self, tool: Tool) -> Text {
        match link::unlink(tool, &self.setup.records, unix_now()) {
            Ok(done) => done.text(),
            Err(error) => error.text(),
        }
    }

    fn relink(&mut self, tool: Tool) -> Text {
        match link::unlink(tool, &self.setup.records, unix_now()) {
            Ok(_) => self.link(tool),
            Err(error) => error.text(),
        }
    }

    fn look(&self, tool: Tool) -> ToolLink {
        let records = &self.setup.records;
        let places = link::places(tool, &self.setup.roots);
        let state = match link::linked(tool, records) {
            Some(linked) => LinkState::On {
                hooks: linked == Linked::Full,
            },
            None if places.as_ref().is_some_and(Places::installed) => LinkState::Off,
            None => LinkState::NotFound,
        };
        let changes = places.map_or_else(Vec::new, |places| changes(tool, &places));
        ToolLink {
            tool,
            state: Some(state),
            route: link::route(tool, records, self.endpoint.address().as_ref()),
            busy: false,
            changes,
        }
    }
}

/// What linking `tool` would add, file by file.
fn changes(tool: Tool, places: &Places) -> Vec<Change> {
    let change = |file: &std::path::Path, what| Change {
        file: file.display().to_string(),
        what,
    };
    let servers = match tool {
        Tool::Codex => Text::AiAddsNotify,
        _ => Text::AiAddsServer,
    };
    let mut all = vec![change(&places.servers, servers)];
    // The same rule as linking: hooks only where the folder is there.
    if let Some(hooks) = &places.hooks
        && hooks.parent().is_some_and(std::path::Path::is_dir)
    {
        all.push(change(hooks, Text::AiAddsHooks));
    }
    all
}

/// The time the names of the backup copies are made from.
fn unix_now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}
