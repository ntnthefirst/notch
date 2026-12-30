//! The thread that does the slow work of the tray, such as asking a
//! network drive what is there, and the way its answers come back.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;

use super::News;
use crate::theme::shelf::TRAY_STOP_WAIT;

/// Tells the owner, from any thread, that there is news.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

type Task = Box<dyn FnOnce() + Send>;

/// Hands news to the thread of the window and wakes it.
#[derive(Clone)]
pub(super) struct Post {
    news: Sender<News>,
    wake: Wake,
}

impl Post {
    pub(super) fn new(wake: Wake) -> (Self, Receiver<News>) {
        let (news, arrived) = mpsc::channel();
        (Self { news, wake }, arrived)
    }

    pub(super) fn send(&self, news: News) {
        // Nobody is left to tell when the app is closing.
        if self.news.send(news).is_ok() {
            (self.wake)();
        }
    }

    pub(super) fn wake(&self) -> Wake {
        Arc::clone(&self.wake)
    }
}

/// Does one task after the other, so a list that is saved twice ends up
/// as it was the second time.
pub(super) struct Worker {
    /// Closed first when this is dropped, which ends the thread.
    tasks: Option<Sender<Task>>,
    /// Closed by the thread when it ends.
    ended: Receiver<()>,
}

impl Worker {
    pub(super) fn start() -> Self {
        let (tasks, waiting) = mpsc::channel::<Task>();
        let (ending, ended) = mpsc::channel();
        let thread = thread::Builder::new().name("notch-tray".to_owned());
        let started = thread.spawn(move || {
            let _ending: Sender<()> = ending;
            for task in waiting {
                task();
            }
        });
        Self {
            tasks: started.is_ok().then_some(tasks),
            ended,
        }
    }

    pub(super) fn run(&self, task: impl FnOnce() + Send + 'static) {
        let task: Task = Box::new(task);
        let left = match &self.tasks {
            Some(tasks) => tasks.send(task).err().map(|unsent| unsent.0),
            None => Some(task),
        };
        // Without a thread it is done here: late is better than never.
        if let Some(task) = left {
            task();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // What was asked is still done, above all the last save. A drive
        // that does not answer must not keep the app from closing.
        self.tasks = None;
        match self.ended.recv_timeout(TRAY_STOP_WAIT) {
            Ok(()) | Err(RecvTimeoutError::Disconnected | RecvTimeoutError::Timeout) => {}
        }
    }
}
