//! A thread that fetches, so the thread that draws never waits for a server.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::{self, JoinHandle};

use crate::json::Value;
use crate::theme::widgets::WIDGETS_MAX;

use super::fetch::{FetchError, Fetcher, Request, Response, SourceError, fetch};
use super::url::HttpsUrl;

const THREAD_NAME: &str = "widget-sources";

/// A source to ask. `tag` comes back with the answer, so the host knows
/// which widget it is for.
#[derive(Debug)]
pub struct Job<T> {
    pub tag: T,
    pub url: HttpsUrl,
}

/// The answer to a [`Job`].
#[derive(Debug)]
pub struct Outcome<T> {
    pub tag: T,
    pub result: Result<Value, SourceError>,
}

/// Owns the fetching thread.
///
/// Dropping the worker tells the thread to stop and does not wait for it:
/// a request that is on its way ends by its own timeouts, and the thread
/// owns everything it still uses. [`Worker::join`] does wait.
pub struct Worker<T> {
    jobs: Option<SyncSender<Job<T>>>,
    outcomes: Receiver<Outcome<T>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> Worker<T> {
    /// Starts the thread. `wake` runs on that thread after every answer,
    /// so the host can wait for a message instead of polling.
    pub fn start<F, W>(fetcher: F, wake: W) -> io::Result<Self>
    where
        F: Fetcher + Send + 'static,
        W: Fn() + Send + 'static,
    {
        // One place per widget is all a host that follows the schedules
        // can fill.
        let (jobs, inbox) = mpsc::sync_channel::<Job<T>>(WIDGETS_MAX);
        let (outbox, outcomes) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let fetcher = Stoppable {
            inner: fetcher,
            stop: Arc::clone(&stop),
        };
        let thread = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                for job in inbox {
                    let result = fetch(&fetcher, &job.url);
                    let outcome = Outcome {
                        tag: job.tag,
                        result,
                    };
                    if outbox.send(outcome).is_err() {
                        break;
                    }
                    wake();
                }
            })?;
        Ok(Self {
            jobs: Some(jobs),
            outcomes,
            stop,
            thread: Some(thread),
        })
    }

    /// Queues a request. Gives back `false` when the queue is full or the
    /// thread has ended; the job is then dropped.
    pub fn request(&self, job: Job<T>) -> bool {
        self.jobs
            .as_ref()
            .is_some_and(|jobs| jobs.try_send(job).is_ok())
    }

    /// The next answer, when one is ready. Never waits.
    pub fn poll(&self) -> Option<Outcome<T>> {
        self.outcomes.try_recv().ok()
    }

    /// Stops the thread and waits until it has ended. Requests that were
    /// still queued are dropped.
    pub fn join(mut self) {
        self.signal();
        if let Some(thread) = self.thread.take() {
            // The thread only ends in a panic if the fetcher panicked;
            // there is nothing left to clean up either way.
            let _ = thread.join();
        }
    }
}

impl<T> Worker<T> {
    fn signal(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Closing the queue ends the thread's loop.
        self.jobs = None;
    }
}

impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        self.signal();
    }
}

/// Refuses to start a request once the worker is stopping, so the redirects
/// of a request in progress and the jobs still queued end at once.
struct Stoppable<F> {
    inner: F,
    stop: Arc<AtomicBool>,
}

impl<F: Fetcher> Fetcher for Stoppable<F> {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(FetchError::Failed);
        }
        self.inner.get(request)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use super::*;
    use crate::widgets::source::Purpose;
    use crate::widgets::source::fetch::testing::{FakeFetcher, moved, ok, status};

    /// The longest wait for something that is certain to happen. It only
    /// ends a test that would hang, so it is far longer than a busy
    /// computer needs.
    const WAIT: Duration = Duration::from_secs(120);

    fn job(tag: u32, url: &str) -> Job<u32> {
        Job {
            tag,
            url: HttpsUrl::parse(url, Purpose::Source).unwrap(),
        }
    }

    /// A worker around a fake fetcher, and a channel that hears each wake.
    fn start(replies: Vec<Result<Response, FetchError>>) -> (Worker<u32>, Receiver<()>) {
        let (woken, wakes) = mpsc::channel();
        let woken = Mutex::new(woken);
        let wake = move || {
            let _ = woken.lock().unwrap().send(());
        };
        let worker = Worker::start(FakeFetcher::new(replies), wake).unwrap();
        (worker, wakes)
    }

    #[test]
    fn nothing_is_ready_before_anything_is_asked() {
        let (worker, _wakes) = start(Vec::new());
        assert!(worker.poll().is_none());
        worker.join();
    }

    #[test]
    fn answers_come_back_with_their_tag_and_a_wake() {
        let (worker, wakes) = start(vec![
            ok(r#"{"n": 1}"#),
            moved(302, "https://cdn.example.net/b"),
            ok(r#"{"n": 2}"#),
            status(500),
        ]);
        assert!(worker.request(job(7, "https://a.example.com/")));
        assert!(worker.request(job(8, "https://b.example.com/")));
        assert!(worker.request(job(9, "https://c.example.com/")));

        let mut outcomes = Vec::new();
        for _ in 0..3 {
            wakes.recv_timeout(WAIT).unwrap();
            outcomes.push(worker.poll().unwrap());
        }
        assert!(worker.poll().is_none());

        let n = |outcome: &Outcome<u32>| {
            let value = outcome.result.as_ref().ok()?;
            value.lookup("n").and_then(Value::as_i64)
        };
        assert_eq!((outcomes[0].tag, n(&outcomes[0])), (7, Some(1)));
        assert_eq!((outcomes[1].tag, n(&outcomes[1])), (8, Some(2)));
        assert_eq!(outcomes[2].tag, 9);
        assert_eq!(outcomes[2].result, Err(SourceError::Status(500)));
        worker.join();
    }

    #[test]
    fn a_stopped_worker_starts_no_request() {
        let stop = Arc::new(AtomicBool::new(true));
        let fetcher = Stoppable {
            // An empty script: the fake panics if it is asked at all.
            inner: FakeFetcher::new(Vec::new()),
            stop,
        };
        let url = HttpsUrl::parse("https://a.example.com/", Purpose::Source).unwrap();
        assert_eq!(
            fetch(&fetcher, &url),
            Err(SourceError::Fetch(FetchError::Failed))
        );
        assert!(fetcher.inner.asked().is_empty());
    }

    #[test]
    fn dropping_the_worker_ends_its_thread() {
        let (worker, wakes) = start(vec![ok("{}")]);
        assert!(worker.request(job(1, "https://a.example.com/")));
        wakes.recv_timeout(WAIT).unwrap();
        drop(worker);
        // The thread owned the other end; once it has ended, the channel
        // reports that nobody can wake it any more.
        assert_eq!(
            wakes.recv_timeout(WAIT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn the_queue_has_a_limit() {
        // The fetcher blocks until the test lets go, so the queue fills.
        struct Blocked(Mutex<Receiver<()>>);
        impl Fetcher for Blocked {
            fn get(&self, _: &Request<'_>) -> Result<Response, FetchError> {
                let _ = self.0.lock().unwrap().recv();
                Err(FetchError::Failed)
            }
        }
        let (release, gate) = mpsc::channel::<()>();
        let worker = Worker::start(Blocked(Mutex::new(gate)), || {}).unwrap();
        let accepted = (0..WIDGETS_MAX + 8)
            .filter(|n| worker.request(job(*n as u32, "https://a.example.com/")))
            .count();
        // The queue holds one job per widget; one more may already be with
        // the fetcher.
        assert!(
            (WIDGETS_MAX..=WIDGETS_MAX + 1).contains(&accepted),
            "{accepted}"
        );
        drop(release);
        worker.join();
    }
}
