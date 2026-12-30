//! What the kit keeps for an element from one frame to the next.

use super::Id;

struct Kept<T> {
    id: Id,
    /// The last frame the element was drawn in.
    frame: u64,
    value: T,
}

/// One value for each element that was drawn in the last frame. An element
/// that is not drawn loses its value, so when it comes back it starts
/// afresh instead of finishing a movement from long ago.
pub(super) struct Store<T> {
    kept: Vec<Kept<T>>,
    frame: u64,
}

impl<T> Default for Store<T> {
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            frame: 0,
        }
    }
}

impl<T> Store<T> {
    /// The value kept for `id`, and whether it was made just now, by `new`,
    /// because there was none.
    pub(super) fn get(&mut self, id: Id, new: impl FnOnce() -> T) -> (&mut T, bool) {
        let frame = self.frame;
        let found = self.kept.iter().position(|kept| kept.id == id);
        let fresh = found.is_none();
        let index = found.unwrap_or(self.kept.len());
        if fresh {
            self.kept.push(Kept {
                id,
                frame,
                value: new(),
            });
        }
        let kept = &mut self.kept[index];
        kept.frame = frame;
        (&mut kept.value, fresh)
    }

    /// The value kept for `id`, when there is one.
    pub(super) fn peek(&self, id: Id) -> Option<&T> {
        let kept = self.kept.iter().find(|kept| kept.id == id)?;
        Some(&kept.value)
    }

    /// The value kept for `id`, to change it between frames. It does not
    /// count as asking for it in this frame.
    pub(super) fn peek_mut(&mut self, id: Id) -> Option<&mut T> {
        let kept = self.kept.iter_mut().find(|kept| kept.id == id)?;
        Some(&mut kept.value)
    }

    /// Ends a frame: forgets every element that was not asked for in it.
    pub(super) fn sweep(&mut self) {
        let frame = self.frame;
        self.kept.retain(|kept| kept.frame == frame);
        self.frame += 1;
    }

    pub(super) fn clear(&mut self) {
        self.kept.clear();
    }

    /// Every value that is kept, in no order that matters.
    pub(super) fn values(&self) -> impl Iterator<Item = &T> {
        self.kept.iter().map(|kept| &kept.value)
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.kept.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Id = Id::new("a");
    const B: Id = Id::new("b");

    #[test]
    fn a_value_is_made_once_and_kept_while_it_is_asked_for() {
        let mut store = Store::default();
        assert_eq!(store.get(A, || 1), (&mut 1, true));
        *store.get(A, || 9).0 = 2;
        store.sweep();
        assert_eq!(store.get(A, || 9), (&mut 2, false));
    }

    #[test]
    fn a_value_that_was_not_asked_for_is_forgotten() {
        let mut store = Store::default();
        store.get(A, || 1);
        store.get(B, || 2);
        store.sweep();
        store.get(B, || 0);
        store.sweep();
        assert_eq!(store.len(), 1);
        assert_eq!(store.get(A, || 5), (&mut 5, true));
        assert_eq!(store.get(B, || 5), (&mut 2, false));
    }

    #[test]
    fn clearing_forgets_everything() {
        let mut store = Store::default();
        store.get(A, || 1);
        assert_eq!(store.peek(A), Some(&1));
        store.clear();
        assert_eq!(store.len(), 0);
        assert_eq!(store.peek(A), None);
    }
}
