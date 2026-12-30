//! State that only the thread it was made on may reach.
//!
//! The COM objects of drag and drop live on the window thread and keep
//! state that is not safe to share. COM promises to call them on that
//! thread only, but that promise is made at run time by other programs,
//! not by the compiler. This wrapper checks it on every access, so a call
//! from anywhere else is turned down instead of being a data race.

use std::mem::ManuallyDrop;
use std::thread::{self, ThreadId};

pub(super) struct ThreadBound<T> {
    owner: ThreadId,
    value: ManuallyDrop<T>,
}

impl<T> ThreadBound<T> {
    pub(super) fn new(value: T) -> Self {
        Self {
            owner: thread::current().id(),
            value: ManuallyDrop::new(value),
        }
    }

    /// The value, on the thread that made it. Nothing on any other.
    pub(super) fn get(&self) -> Option<&T> {
        self.on_owner().then(|| &*self.value)
    }

    fn on_owner(&self) -> bool {
        thread::current().id() == self.owner
    }
}

impl<T> Drop for ThreadBound<T> {
    fn drop(&mut self) {
        // On another thread the value is left where it is. Dropping it
        // there would touch state that belongs to its own thread; a leak
        // is the lesser harm, and it only happens when someone else broke
        // the rules of COM.
        if self.on_owner() {
            // SAFETY: the value is dropped here and nowhere else, and
            // `self` is not used after this.
            unsafe { ManuallyDrop::drop(&mut self.value) };
        }
    }
}

// SAFETY: the value is only ever reached, and only ever dropped, on the
// thread that created it. Every other thread sees nothing but the id of
// that thread, which is plain data.
unsafe impl<T> Send for ThreadBound<T> {}
// SAFETY: as above; `get` gives out a reference on the owning thread only.
unsafe impl<T> Sync for ThreadBound<T> {}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::thread;

    use super::*;

    #[test]
    fn the_owning_thread_reaches_the_value() {
        let bound = ThreadBound::new(Cell::new(7));
        bound.get().unwrap().set(8);
        assert_eq!(bound.get().unwrap().get(), 8);
    }

    #[test]
    fn another_thread_reaches_nothing() {
        let bound = ThreadBound::new(Cell::new(7));
        let seen = thread::scope(|scope| {
            let other = scope.spawn(|| bound.get().is_some());
            other.join().unwrap()
        });
        assert!(!seen);
        assert!(bound.get().is_some());
    }

    #[test]
    fn the_value_is_dropped_on_its_own_thread() {
        let alive = Rc::new(());
        let bound = ThreadBound::new(Rc::clone(&alive));
        assert_eq!(Rc::strong_count(&alive), 2);
        drop(bound);
        assert_eq!(Rc::strong_count(&alive), 1);
    }

    #[test]
    fn the_value_is_left_alone_when_dropped_elsewhere() {
        let alive = Rc::new(());
        let bound = ThreadBound::new(Rc::clone(&alive));
        thread::spawn(move || drop(bound)).join().unwrap();
        // Not dropped: the count was never touched from the other thread.
        assert_eq!(Rc::strong_count(&alive), 2);
    }
}
