//! What happened in the panel that a tool may want to know: an answer, a
//! question that ended without one, a press on a widget button, a notice
//! the user closed.
//!
//! Events wait in one queue of a fixed size. Every client has its own
//! place in it, so each event reaches a client once, and a client that
//! reads rarely is told how many events it lost instead of getting stale
//! ones. A client starts at the end of the queue: it hears what happens
//! from its first contact on, never what happened before.

use std::collections::VecDeque;

use super::questions::NoAnswer;
use crate::theme::ai as limits;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// The user answered a question of this client.
    Answered {
        question: u64,
        index: usize,
        option: String,
    },
    /// A question of this client ended without an answer.
    Unanswered { question: u64, reason: NoAnswer },
    /// The user pressed a widget button that reports an action.
    Action { widget: String, action: String },
    /// The user closed a notice of this client.
    Dismissed { notice: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Rises by one with every event in the panel.
    pub seq: u64,
    /// How long ago it happened.
    pub age_ms: u64,
    pub kind: EventKind,
}

/// What one read gives a client.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Batch {
    pub events: Vec<Event>,
    /// How many events meant for this client fell out of the queue before
    /// it read them.
    pub missed: u64,
}

#[derive(Clone, Debug)]
struct Entry {
    seq: u64,
    at_ms: u64,
    /// The one client this is for, or nobody in particular.
    to: Option<String>,
    kind: EventKind,
}

impl Entry {
    fn is_for(&self, client: &str) -> bool {
        self.to.as_deref().is_none_or(|to| to == client)
    }
}

#[derive(Clone, Debug)]
struct Reader {
    client: String,
    /// The last event this client has been given or has passed over.
    cursor: u64,
    missed: u64,
    seen_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Events {
    entries: VecDeque<Entry>,
    last_seq: u64,
    readers: Vec<Reader>,
}

impl Events {
    pub(super) fn push(&mut self, to: Option<&str>, kind: EventKind, now_ms: u64) {
        if self.entries.len() >= limits::EVENTS_MAX {
            if let Some(lost) = self.entries.pop_front() {
                for reader in &mut self.readers {
                    if reader.cursor < lost.seq && lost.is_for(&reader.client) {
                        reader.missed += 1;
                    }
                }
            }
        }
        self.last_seq += 1;
        self.entries.push_back(Entry {
            seq: self.last_seq,
            at_ms: now_ms,
            to: to.map(str::to_owned),
            kind,
        });
    }

    /// Notes that the client is there. A new client starts at the end of
    /// the queue.
    pub(super) fn touch(&mut self, client: &str, now_ms: u64) {
        self.reader(client, now_ms);
    }

    /// The next events for this client, oldest first, at most `max`.
    pub(super) fn read(&mut self, client: &str, max: u32, now_ms: u64) -> Batch {
        let max = max.clamp(1, limits::EVENTS_PER_READ_MAX) as usize;
        let index = self.reader(client, now_ms);
        let Some(reader) = self.readers.get_mut(index) else {
            return Batch::default();
        };
        let mut events = Vec::new();
        for entry in &self.entries {
            if entry.seq <= reader.cursor {
                continue;
            }
            if entry.is_for(client) {
                if events.len() == max {
                    break;
                }
                events.push(Event {
                    seq: entry.seq,
                    age_ms: now_ms.saturating_sub(entry.at_ms),
                    kind: entry.kind.clone(),
                });
            }
            reader.cursor = entry.seq;
        }
        Batch {
            events,
            missed: std::mem::take(&mut reader.missed),
        }
    }

    pub(super) fn forget(&mut self, client: &str) {
        self.readers.retain(|reader| reader.client != client);
    }

    /// The position of this client's reader, added when it is new.
    fn reader(&mut self, client: &str, now_ms: u64) -> usize {
        if let Some(index) = self.readers.iter().position(|r| r.client == client) {
            self.readers[index].seen_ms = now_ms;
            return index;
        }
        if self.readers.len() >= limits::CLIENTS_MAX {
            let idlest = self
                .readers
                .iter()
                .enumerate()
                .min_by_key(|(_, reader)| reader.seen_ms)
                .map(|(index, _)| index);
            if let Some(index) = idlest {
                self.readers.remove(index);
            }
        }
        self.readers.push(Reader {
            client: client.to_owned(),
            cursor: self.last_seq,
            missed: 0,
            seen_ms: now_ms,
        });
        self.readers.len() - 1
    }
}
