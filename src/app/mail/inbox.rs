//! One account: its connection, when to try again, and the messages it
//! has brought.

use super::worker::Worker;
use crate::mail::account::Standing;
use crate::mail::body::Body;
use crate::mail::{Failure, Summary};
use crate::theme::mail::{KEPT_BODIES, RETRY_MS};

pub(super) struct Inbox {
    pub(super) id: u32,
    pub(super) standing: Standing,
    pub(super) list: Vec<Summary>,
    /// The messages that were read last, the last one at the end. `None`
    /// for one that is gone.
    bodies: Vec<(u32, Option<Body>)>,
    pub(super) worker: Option<Worker>,
    /// The number of its connection.
    pub(super) run: u64,
    /// How many attempts failed in a row.
    failed: usize,
    /// When the next attempt is due.
    pub(super) again: Option<u64>,
}

impl Inbox {
    pub(super) fn new(id: u32) -> Self {
        Self {
            id,
            standing: Standing::Resting,
            list: Vec::new(),
            bodies: Vec::new(),
            worker: None,
            run: 0,
            failed: 0,
            again: None,
        }
    }

    /// Whether a connection may be made now.
    pub(super) fn may_start(&self, now: u64) -> bool {
        let passes = !matches!(self.standing, Standing::Failed(why) if !why.can_pass());
        self.worker.is_none() && passes && self.again.is_none_or(|at| at <= now)
    }

    /// Forgets what went wrong, for an attempt the user asks for.
    pub(super) fn forgive(&mut self) {
        if self.worker.is_none() {
            self.standing = Standing::Resting;
            self.failed = 0;
            self.again = None;
        }
    }

    pub(super) fn left(&mut self, why: Failure, now: u64) {
        self.worker = None;
        self.standing = Standing::Failed(why);
        let pause = RETRY_MS[self.failed.min(RETRY_MS.len() - 1)];
        self.again = why.can_pass().then(|| now.saturating_add(pause));
        self.failed += 1;
    }

    pub(super) fn listed(&mut self, list: Vec<Summary>) {
        self.standing = Standing::Connected;
        self.failed = 0;
        let here = |uid: u32| list.iter().any(|message| message.uid == uid);
        self.bodies.retain(|(uid, _)| here(*uid));
        self.list = list;
    }

    /// Ends the connection, when nobody looks any more.
    pub(super) fn rest(&mut self) {
        self.worker = None;
        self.bodies.clear();
        if matches!(self.standing, Standing::Connecting | Standing::Connected) {
            self.standing = Standing::Resting;
        }
    }

    pub(super) fn keep(&mut self, uid: u32, body: Option<Body>) {
        self.bodies.retain(|(known, _)| *known != uid);
        if self.bodies.len() >= KEPT_BODIES {
            self.bodies.remove(0);
        }
        self.bodies.push((uid, body));
    }

    pub(super) fn body(&self, uid: u32) -> Option<&Option<Body>> {
        let found = self.bodies.iter().find(|(known, _)| *known == uid);
        found.map(|(_, body)| body)
    }

    pub(super) fn message_mut(&mut self, uid: u32) -> Option<&mut Summary> {
        self.list.iter_mut().find(|message| message.uid == uid)
    }
}
