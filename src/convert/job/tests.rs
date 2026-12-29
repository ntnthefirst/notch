use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use super::*;

/// An engine made from a closure.
struct Fake<F>(F);

impl<F> Engine for Fake<F>
where
    F: Fn(&Task) -> Result<Vec<PathBuf>, Stop> + Send + 'static,
{
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        (self.0)(task)
    }
}

fn start<F>(run: F) -> Job
where
    F: Fn(&Task) -> Result<Vec<PathBuf>, Stop> + Send + 'static,
{
    Job::start(Box::new(Fake(run)), || {})
}

/// Keeps going until the job is cancelled.
fn until_cancelled(task: &Task) -> Result<Vec<PathBuf>, Stop> {
    loop {
        task.check()?;
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_job_that_succeeds_hands_over_what_it_made() {
    let made = vec![PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
    let job = {
        let made = made.clone();
        start(move |task| {
            task.progress(0.5);
            Ok(made.clone())
        })
    };
    assert_eq!(job.wait(), Outcome::Done(made));
}

#[test]
fn a_finished_job_is_at_full_progress() {
    let job = start(|_| Ok(Vec::new()));
    while job.outcome().is_none() {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(job.progress(), 1.0);
    assert_eq!(job.outcome(), Some(Outcome::Done(Vec::new())));
}

#[test]
fn a_job_that_fails_gives_its_reason() {
    let job = start(|_| Err(Text::ConvertFailed.into()));
    assert_eq!(job.wait(), Outcome::Failed(Text::ConvertFailed));
}

#[test]
fn a_cancelled_job_stops_and_says_so() {
    let job = start(until_cancelled);
    assert_eq!(job.outcome(), None);
    job.cancel();
    assert_eq!(job.wait(), Outcome::Cancelled);
}

#[test]
fn dropping_a_job_stops_its_work_first() {
    let stopped = Arc::new(AtomicBool::new(false));
    let job = {
        let stopped = Arc::clone(&stopped);
        start(move |task| {
            let result = until_cancelled(task);
            stopped.store(true, Ordering::Relaxed);
            result
        })
    };
    drop(job);
    assert!(stopped.load(Ordering::Relaxed));
}

#[test]
fn an_engine_that_panics_is_a_failure_not_a_crash() {
    let job = start(|_| panic!("deliberate, to test the job"));
    assert_eq!(job.wait(), Outcome::Failed(Text::ConvertFailed));
}

#[test]
fn progress_stays_between_nothing_and_everything_and_never_goes_back() {
    let task = Task::alone();
    assert_eq!(task.reached(), 0.0);
    task.progress(0.4);
    assert_eq!(task.reached(), 0.4);
    task.progress(0.2);
    assert_eq!(task.reached(), 0.4);
    task.progress(f32::NAN);
    task.progress(-3.0);
    assert_eq!(task.reached(), 0.4);
    task.progress(7.0);
    assert_eq!(task.reached(), 1.0);
}

#[test]
fn progress_within_a_step_counts_towards_the_whole() {
    let task = Task::alone();
    task.progress_in(0, 4, 0.5);
    assert_eq!(task.reached(), 0.125);
    task.progress_in(3, 4, 1.0);
    assert_eq!(task.reached(), 1.0);
    // No steps at all is one step, not a division by zero.
    Task::alone().progress_in(0, 0, 0.5);
}

#[test]
fn the_host_is_woken_for_real_progress_only() {
    let woken = Arc::new(AtomicUsize::new(0));
    let task = {
        let woken = Arc::clone(&woken);
        Task::watched(move || {
            woken.fetch_add(1, Ordering::Relaxed);
        })
    };
    for thousandth in 0..=1_000 {
        task.progress(thousandth as f32 / 1_000.0);
    }
    let wakes = woken.load(Ordering::Relaxed);
    assert!((50..=100).contains(&wakes), "{wakes}");
}

#[test]
fn the_host_is_woken_when_the_job_ends() {
    let woken = Arc::new(AtomicUsize::new(0));
    let job = {
        let woken = Arc::clone(&woken);
        let engine = Fake(|_: &Task| Ok(Vec::new()));
        Job::start(Box::new(engine), move || {
            woken.fetch_add(1, Ordering::Relaxed);
        })
    };
    job.wait();
    assert_eq!(woken.load(Ordering::Relaxed), 1);
}

#[test]
fn a_cancelled_task_tells_its_engine_to_stop() {
    let task = Task::alone();
    assert_eq!(task.check(), Ok(()));
    task.cancel();
    assert_eq!(task.check(), Err(Stop::Cancelled));
    assert!(task.cancel_flag().load(Ordering::Relaxed));
}
