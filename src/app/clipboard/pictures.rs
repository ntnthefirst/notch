//! The copied pictures at the size they are shown at, unpacked on a thread
//! of their own and kept only while the page shows them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use super::Wake;
use crate::clipboard::item::PixelHandle;
use crate::platform::artwork;
use crate::platform::bitmap::Pixels;
use crate::platform::thumbnails::Found;

/// One picture at one size.
type Key = (u64, u32);

struct Order {
    key: Key,
    /// The picture as the history keeps it.
    file: Vec<u8>,
}

type Unpacked = (Key, Option<Pixels>);

struct Thread {
    orders: Sender<Order>,
    done: Receiver<Unpacked>,
}

#[derive(Default)]
struct State {
    /// From the first picture that is asked for.
    thread: Option<Thread>,
    kept: HashMap<Key, Found>,
}

pub(super) struct Pictures {
    wake: Wake,
    state: RefCell<State>,
}

impl Pictures {
    pub(super) fn new(wake: Wake) -> Self {
        Self {
            wake,
            state: RefCell::default(),
        }
    }

    /// The picture `handle` with its longest side at most `longest`
    /// pixels. `file` gives its bytes, and is asked only for a picture
    /// that has to be made.
    pub(super) fn find<'f>(
        &self,
        handle: PixelHandle,
        longest: u32,
        file: impl FnOnce() -> Option<&'f [u8]>,
    ) -> Found {
        let key = (handle.0, longest);
        let mut state = self.state.borrow_mut();
        if let Some(found) = state.kept.get(&key) {
            return found.clone();
        }
        let found = match file() {
            Some(file) if self.order(&mut state, key, file) => Found::Waiting,
            _ => Found::Failed,
        };
        state.kept.insert(key, found.clone());
        found
    }

    fn order(&self, state: &mut State, key: Key, file: &[u8]) -> bool {
        if state.thread.is_none() {
            state.thread = start(Wake::clone(&self.wake)).ok();
        }
        let order = Order {
            key,
            file: file.to_vec(),
        };
        let thread = state.thread.as_ref();
        thread.is_some_and(|thread| thread.orders.send(order).is_ok())
    }

    /// Takes in what the thread has made. Returns whether there is
    /// something new to draw.
    pub(super) fn take_in(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let Some(thread) = &state.thread else {
            return false;
        };
        let mut new = false;
        for (key, pixels) in thread.done.try_iter() {
            // One that was let go of meanwhile is not wanted any more.
            if let Some(found) = state.kept.get_mut(&key) {
                *found = pixels.map_or(Found::Failed, |pixels| Found::Ready(Arc::new(pixels)));
                new = true;
            }
        }
        new
    }

    /// Lets go of every picture.
    pub(super) fn clear(&self) {
        self.state.borrow_mut().kept = HashMap::new();
    }

    #[cfg(all(test, feature = "dev"))]
    pub(super) fn kept(&self) -> usize {
        self.state.borrow().kept.len()
    }
}

/// The thread ends when the sender of its orders is dropped.
fn start(wake: Wake) -> io::Result<Thread> {
    let (orders, asked) = mpsc::channel::<Order>();
    let (made, done) = mpsc::channel();
    let name = "clipboard pictures".to_owned();
    thread::Builder::new().name(name).spawn(move || {
        for order in asked {
            let pixels = artwork::decode(&order.file, order.key.1).ok();
            if made.send((order.key, pixels)).is_err() {
                break;
            }
            wake();
        }
    })?;
    Ok(Thread { orders, done })
}
