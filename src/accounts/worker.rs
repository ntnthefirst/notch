//! The thread that talks to the servers of the accounts.

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use super::discover::{self, Seen};
use super::door::Door;
use super::provider::Provider;
use super::secret::Credential;
use super::shelf::Shelf;
use super::sync::{self, Sync};
use crate::calendar::date::Date;
use crate::calendar::sync::Failure;
use crate::net::{Fetcher, HttpsUrl};

/// An account to bring up to date, or to find the calendars of.
pub struct Job {
    pub account: u32,
    /// Comes back with the result, to tell it from that of an earlier job.
    pub ticket: u64,
    pub provider: Provider,
    pub server: HttpsUrl,
    pub user: String,
    pub credential: Credential,
    /// Where its calendars are, when that is known.
    pub home: Option<HttpsUrl>,
    pub calendars: Vec<Copy>,
    pub today: Date,
    /// The calendar and the path of an event whose change is not to go out
    /// yet.
    pub held: Option<(u32, String)>,
}

/// A calendar as it is here.
pub struct Copy {
    pub calendar: u32,
    pub url: String,
    pub shelf: Arc<Shelf>,
}

/// What came of a job.
pub struct Done {
    pub account: u32,
    pub ticket: u64,
    /// Where the calendars are, and which ones there are.
    pub listed: Result<(HttpsUrl, Vec<Seen>), Failure>,
    pub calendars: Vec<(u32, sync::Done)>,
}

/// Jobs go in one by one and are done in that order.
pub struct Worker {
    jobs: Sender<Job>,
    done: Receiver<Done>,
}

impl Worker {
    /// Starts the thread. It sleeps until there is a job, and ends by itself
    /// after the one it is busy with when the worker is dropped: an app that
    /// is closing must not hang on a slow server. What the user changed is
    /// on disk before it gets here. `notify` is called after each job.
    pub fn start(
        fetcher: Arc<dyn Fetcher + Send + std::marker::Sync>,
        notify: Arc<dyn Fn() + Send + std::marker::Sync>,
    ) -> io::Result<Self> {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, done) = channel::<Done>();
        thread::Builder::new()
            .name("calendar-accounts".to_owned())
            .spawn(move || {
                for job in inbox {
                    if outbox.send(carry_out(&*fetcher, job)).is_err() {
                        break;
                    }
                    notify();
                }
            })?;
        Ok(Self { jobs, done })
    }

    /// Hands over a job. `false` when the thread is gone.
    pub fn send(&self, job: Job) -> bool {
        self.jobs.send(job).is_ok()
    }

    /// The jobs that ended since the last call, without waiting.
    pub fn take(&self) -> Vec<Done> {
        self.done.try_iter().collect()
    }
}

pub(super) fn carry_out(fetcher: &dyn Fetcher, job: Job) -> Done {
    let door = Door::new(
        fetcher,
        job.provider,
        &job.server,
        &job.user,
        &job.credential,
    );
    let listed = list(&door, &job);
    let mut calendars = Vec::new();
    if let Ok((_, seen)) = &listed {
        // Trouble that the next calendar would only meet again.
        let mut shut = None;
        for copy in &job.calendars {
            let there = seen.iter().find(|seen| seen.is_at(&copy.url));
            let done = match (shut, there) {
                (None, Some(seen)) => Sync {
                    door: &door,
                    seen,
                    shelf: &copy.shelf,
                    today: job.today,
                    held: match &job.held {
                        Some((calendar, href)) if *calendar == copy.calendar => Some(href),
                        _ => None,
                    },
                }
                .run(),
                (shut, _) => sync::Done {
                    failure: Some(shut.unwrap_or(Failure::Gone)),
                    ..sync::Done::default()
                },
            };
            shut = shut.or(done.failure.filter(|failure| {
                matches!(
                    failure,
                    Failure::SignIn | Failure::Offline | Failure::Timeout
                )
            }));
            calendars.push((copy.calendar, done));
        }
    }
    Done {
        account: job.account,
        ticket: job.ticket,
        listed,
        calendars,
    }
}

fn list(door: &Door<'_>, job: &Job) -> Result<(HttpsUrl, Vec<Seen>), Failure> {
    if let Some(home) = &job.home {
        match discover::list(door, home) {
            Ok(seen) => return Ok((home.clone(), seen)),
            // The calendars moved.
            Err(Failure::Gone) => {}
            Err(failure) => return Err(failure),
        }
    }
    let home = discover::home(door, &job.provider.doors(&job.server, &job.user))?;
    let seen = discover::list(door, &home)?;
    Ok((home, seen))
}
