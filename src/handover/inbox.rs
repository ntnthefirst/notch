//! The panel's side: takes the files that helpers bring, and gives each
//! selection to a callback as one event.
//!
//! The pipe lets in only the signed-in user, but any program of that user
//! can write to it. So what comes in is checked again here, and the inbox
//! does nothing with a file beyond passing its path on.

use std::path::{Path, PathBuf};

use super::{Collector, Incoming};
use crate::ipc::{Request, Response};
use crate::theme::handover::{FILES_MAX, PATH_MAX_UNITS};

/// Said to a helper that sent something other than whole paths.
pub const NOT_WHOLE_PATHS: &str = "Notch takes whole paths only.";
/// Said to a helper whose files are more than the panel takes in one go.
pub const TOO_MANY: &str = "That is too many files at once.";

/// Where files from outside come in. `deliver` gets every selection once
/// it is complete.
pub struct Inbox<F> {
    waiting: Collector,
    deliver: F,
}

impl<F: FnMut(Incoming)> Inbox<F> {
    pub const fn new(deliver: F) -> Self {
        Self {
            waiting: Collector::new(),
            deliver,
        }
    }

    /// Answers a request that brings files, and keeps them until their
    /// selection is complete. Any other request comes back untouched: it
    /// is for another part of the panel.
    ///
    /// `now_ms` is the time on the panel's clock. Afterwards
    /// [`Inbox::next_tick_ms`] says when to call [`Inbox::tick`].
    pub fn take(&mut self, request: Request, now_ms: u64) -> Result<Response, Request> {
        let Request::Files { action, files } = request else {
            return Err(request);
        };
        if files.len() > FILES_MAX {
            return Ok(refused(TOO_MANY));
        }
        if !files.iter().all(|file| is_whole(file)) {
            return Ok(refused(NOT_WHOLE_PATHS));
        }
        let count = files.len() as u64;
        let paths = files.into_iter().map(PathBuf::from).collect();
        Ok(match self.waiting.add(action, paths, now_ms) {
            Ok(()) => Response::Taken { files: count },
            Err(_) => refused(TOO_MANY),
        })
    }

    /// Gives the callback every selection that is complete at `now_ms`.
    /// Returns when to call again, like [`Inbox::next_tick_ms`].
    pub fn tick(&mut self, now_ms: u64) -> Option<u64> {
        for incoming in self.waiting.due(now_ms) {
            (self.deliver)(incoming);
        }
        self.next_tick_ms()
    }

    /// The moment the next selection is complete. Nothing while no files
    /// are waiting: the panel sets a timer for this, and none otherwise.
    pub fn next_tick_ms(&self) -> Option<u64> {
        self.waiting.next_due_ms()
    }
}

fn refused(why: &str) -> Response {
    Response::Refused(why.to_owned())
}

/// Whether this is a path the panel can use as it stands: whole, of a
/// length Windows knows, and without a character that would cut it short.
fn is_whole(file: &str) -> bool {
    Path::new(file).is_absolute()
        && file.encode_utf16().count() <= PATH_MAX_UNITS
        && !file.contains('\0')
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::ai::hub::Client;
    use crate::shelf::targets::Target;
    use crate::theme::handover::QUIET_MS;

    const START: u64 = 5_000;

    type Seen = Rc<RefCell<Vec<Incoming>>>;

    fn inbox() -> (Inbox<impl FnMut(Incoming)>, Seen) {
        let seen = Seen::default();
        let sink = Rc::clone(&seen);
        let inbox = Inbox::new(move |incoming| sink.borrow_mut().push(incoming));
        (inbox, seen)
    }

    fn files(action: Target, names: &[&str]) -> Request {
        Request::Files {
            action,
            files: names.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    #[test]
    fn files_are_taken_and_arrive_as_one_event_after_the_quiet_moment() {
        let (mut inbox, seen) = inbox();
        assert_eq!(inbox.next_tick_ms(), None);

        let first = files(Target::Keep, &[r"C:\a b.txt"]);
        assert_eq!(inbox.take(first, START), Ok(Response::Taken { files: 1 }));
        let more = files(Target::Keep, &[r"C:\c.txt", r"\\nas\share\d.txt"]);
        assert_eq!(
            inbox.take(more, START + 20),
            Ok(Response::Taken { files: 2 })
        );
        assert!(seen.borrow().is_empty());

        let due = START + 20 + QUIET_MS;
        assert_eq!(inbox.next_tick_ms(), Some(due));
        assert_eq!(inbox.tick(due - 1), Some(due));
        assert!(seen.borrow().is_empty());

        assert_eq!(inbox.tick(due), None);
        assert_eq!(
            *seen.borrow(),
            [Incoming {
                action: Target::Keep,
                files: vec![
                    PathBuf::from(r"C:\a b.txt"),
                    PathBuf::from(r"C:\c.txt"),
                    PathBuf::from(r"\\nas\share\d.txt"),
                ],
            }]
        );
        assert_eq!(inbox.tick(due + QUIET_MS), None);
        assert_eq!(seen.borrow().len(), 1);
    }

    #[test]
    fn a_request_that_brings_no_files_is_for_someone_else() {
        let (mut inbox, seen) = inbox();
        let other = Request::Bye {
            client: Client {
                id: "mcp-1".to_owned(),
                tool: None,
                cwd: String::new(),
            },
        };
        assert_eq!(inbox.take(other.clone(), START), Err(other));
        assert_eq!(inbox.tick(START + QUIET_MS), None);
        assert!(seen.borrow().is_empty());
    }

    #[test]
    fn anything_but_whole_paths_is_refused_and_none_of_it_is_kept() {
        let (mut inbox, seen) = inbox();
        let long = format!(r"C:\{}", "a".repeat(PATH_MAX_UNITS));
        for bad in [
            "a.txt",
            r"..\a.txt",
            r"\a.txt",
            "C:a.txt",
            "",
            "C:\\a\0b.txt",
            long.as_str(),
        ] {
            let request = files(Target::Keep, &[r"C:\good.txt", bad]);
            assert_eq!(
                inbox.take(request, START),
                Ok(Response::Refused(NOT_WHOLE_PATHS.to_owned())),
                "{bad:?}"
            );
        }
        assert_eq!(inbox.next_tick_ms(), None);
        assert!(seen.borrow().is_empty());
    }

    #[test]
    fn more_files_than_fit_are_refused_whether_at_once_or_bit_by_bit() {
        let (mut inbox, seen) = inbox();
        let name = |number: usize| format!(r"C:\map\{number}.txt");
        let request = |range: std::ops::Range<usize>| Request::Files {
            action: Target::Convert,
            files: range.map(name).collect(),
        };
        let too_many = Ok(Response::Refused(TOO_MANY.to_owned()));

        assert_eq!(inbox.take(request(0..FILES_MAX + 1), START), too_many);
        assert_eq!(inbox.next_tick_ms(), None);

        let taken = Response::Taken {
            files: FILES_MAX as u64,
        };
        assert_eq!(inbox.take(request(0..FILES_MAX), START), Ok(taken));
        assert_eq!(
            inbox.take(request(FILES_MAX..FILES_MAX + 1), START),
            too_many
        );

        inbox.tick(START + QUIET_MS);
        assert_eq!(seen.borrow()[0].files.len(), FILES_MAX);
    }

    #[test]
    fn a_request_without_files_is_taken_and_starts_nothing() {
        let (mut inbox, seen) = inbox();
        let none = files(Target::Phone, &[]);
        assert_eq!(inbox.take(none, START), Ok(Response::Taken { files: 0 }));
        assert_eq!(inbox.next_tick_ms(), None);
        assert_eq!(inbox.tick(START + QUIET_MS), None);
        assert!(seen.borrow().is_empty());
    }
}
