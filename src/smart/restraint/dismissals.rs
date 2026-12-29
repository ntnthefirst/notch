//! How often the user waved each offer away, per kind of offer and app.

use std::collections::BTreeMap;

use super::OfferKind;
use crate::smart::app;
use crate::smart::records::{self, ImportError};
use crate::theme::smart as tuning;

const KIND: &str = "notch-dismissals";
const VERSION: u32 = 1;

type Key = (OfferKind, String);

/// Counts dismissals in a row. Only offers and app names are kept, never
/// what an offer was about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dismissals {
    counts: BTreeMap<Key, u8>,
}

impl Dismissals {
    /// Whether this offer is no longer made for the app `process`.
    pub fn is_silenced(&self, kind: OfferKind, process: &str) -> bool {
        self.is_silenced_key(&key(kind, process))
    }

    /// Counts one more dismissal of this offer for the app `process`.
    pub fn count(&mut self, kind: OfferKind, process: &str) {
        self.count_key(key(kind, process));
    }

    /// Clears the count of this offer for the app `process`.
    pub fn forgive(&mut self, kind: OfferKind, process: &str) {
        self.forgive_key(&key(kind, process));
    }

    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// Forgets everything, so each offer is made again.
    pub fn reset(&mut self) {
        self.counts.clear();
    }

    pub(super) fn is_silenced_key(&self, key: &Key) -> bool {
        self.counts
            .get(key)
            .is_some_and(|count| *count >= tuning::DISMISS_LIMIT)
    }

    pub(super) fn count_key(&mut self, key: Key) {
        let count = self.counts.entry(key.clone()).or_insert(0);
        *count = count.saturating_add(1).min(tuning::DISMISS_LIMIT);
        self.make_room(&key);
    }

    pub(super) fn forgive_key(&mut self, key: &Key) {
        self.counts.remove(key);
    }

    /// Keeps the memory small: the offer that was dismissed least makes
    /// room, never the one just counted.
    fn make_room(&mut self, keep: &Key) {
        while self.counts.len() > tuning::DISMISSALS_MAX {
            let least = self
                .counts
                .iter()
                .filter(|(key, _)| *key != keep)
                .min_by_key(|(_, count)| **count)
                .map(|(key, _)| key.clone());
            let Some(key) = least else { break };
            self.counts.remove(&key);
        }
    }

    /// Everything as text, for storage. See [`Dismissals::import`].
    ///
    /// ```text
    /// notch-dismissals<TAB>1
    /// <kind of offer><TAB><app><TAB><dismissals in a row>
    /// ```
    pub fn export(&self) -> String {
        let mut writer = records::Writer::new(KIND, VERSION);
        for ((kind, app), count) in &self.counts {
            writer.record(&[kind.id(), app, &count.to_string()]);
        }
        writer.finish()
    }

    /// Reads back what [`Dismissals::export`] wrote. A kind of offer this
    /// version does not know is skipped, so nothing else is lost with it.
    pub fn import(text: &str) -> Result<Self, ImportError> {
        let mut dismissals = Self::default();
        for record in records::read(text, KIND, VERSION)? {
            let bad = ImportError::BadLine(record.line);
            let [kind, owner, count] = record.fields.as_slice() else {
                return Err(bad);
            };
            let owner = match *owner {
                "" => String::new(),
                named => app::name(named).ok_or(bad)?,
            };
            let count: u8 = count.parse().map_err(|_| bad)?;
            let Some(kind) = OfferKind::from_id(kind) else {
                continue;
            };
            if count > 0 {
                let key = (kind, owner);
                let count = count.min(tuning::DISMISS_LIMIT);
                dismissals.counts.insert(key.clone(), count);
                dismissals.make_room(&key);
            }
        }
        Ok(dismissals)
    }
}

/// An app whose name cannot be remembered shares the nameless key: its
/// offers are still counted, together.
fn key(kind: OfferKind, process: &str) -> Key {
    (kind, app::key(process).unwrap_or_default())
}
