//! Commands in the order they were given.
//!
//! Carrying out a command can make Windows deliver the next message before
//! it returns, and whoever hears a command may ask the panel for something
//! on the spot. Either way the controller answers with new commands while
//! older ones still wait. Each command changes what the one before it left
//! behind, so they only add up in the order they were given: a "stop
//! listening" must not be overtaken by the "start listening" of an older
//! answer.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

/// What still has to be carried out, oldest first.
pub(super) struct Backlog<T> {
    waiting: RefCell<VecDeque<T>>,
    at_work: Cell<bool>,
}

impl<T> Default for Backlog<T> {
    fn default() -> Self {
        Self {
            waiting: RefCell::new(VecDeque::new()),
            at_work: Cell::new(false),
        }
    }
}

impl<T> Backlog<T> {
    /// Adds `more` and carries out everything that waits, oldest first.
    /// Called from inside `carry`, it only adds: the call that is at work
    /// gets to it in turn. Returns whether this call did the work.
    pub(super) fn work_off(&self, more: Vec<T>, mut carry: impl FnMut(T)) -> bool {
        self.add(more);
        if self.at_work.replace(true) {
            return false;
        }
        while let Some(next) = self.take() {
            carry(next);
        }
        self.at_work.set(false);
        true
    }

    // The list is only ever held for the length of these two: never while
    // something is carried out, which is when the next call comes in.
    fn add(&self, more: Vec<T>) {
        if let Ok(mut waiting) = self.waiting.try_borrow_mut() {
            waiting.extend(more);
        }
    }

    fn take(&self) -> Option<T> {
        self.waiting.try_borrow_mut().ok()?.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_carried_out_in_the_order_it_was_given() {
        let backlog = Backlog::default();
        let mut done = Vec::new();
        assert!(backlog.work_off(vec![1, 2, 3], |item| done.push(item)));
        assert!(backlog.work_off(Vec::new(), |item| done.push(item)));
        assert!(backlog.work_off(vec![4], |item| done.push(item)));
        assert_eq!(done, [1, 2, 3, 4]);
    }

    #[test]
    fn what_is_given_during_the_work_waits_its_turn() {
        let backlog = Backlog::default();
        let done = RefCell::new(Vec::new());
        let outermost = backlog.work_off(vec![1, 2, 3], |item| {
            done.borrow_mut().push(item);
            if item == 2 {
                // As when carrying out the second command makes the
                // controller answer with two more.
                let inner = backlog.work_off(vec![20, 21], |item| {
                    done.borrow_mut().push(item + 1000);
                });
                assert!(!inner);
            }
            if item == 20 {
                assert!(!backlog.work_off(vec![200], |_| {}));
            }
        });
        assert!(outermost);
        assert_eq!(*done.borrow(), [1, 2, 3, 20, 21, 200]);
    }
}
