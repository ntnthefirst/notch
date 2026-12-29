//! Local counters that learn habits: which page of the notch is opened
//! from which app, and which format files from that app are converted to.
//!
//! Only names are kept: the app, the page, the format. Never a file, a
//! title or anything typed. Every use counts as one, and all counts halve
//! every [`tuning::COUNTER_HALF_LIFE_DAYS`] days, so an old habit fades
//! and is forgotten in the end.
//!
//! Time is passed in as milliseconds since the Unix epoch, because the
//! counters outlive a restart. Saving them is up to the host:
//! [`Counters::export`] and [`Counters::import`] turn them into text and
//! back.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::app;
use super::records::{self, ImportError};
use crate::strings::Text;
use crate::theme::clock::DAY_MS;
use crate::theme::smart as tuning;

#[cfg(test)]
mod storage_tests;
#[cfg(test)]
mod tests;

const KIND: &str = "notch-counters";
const VERSION: u32 = 1;
const DECAYED_TO: &str = "decayed-to";
/// Weights are whole thousandths of a use, so decay needs no fractions
/// and the export is plain numbers that read back exactly.
const ONE_USE: u32 = 1_000;
const MAX_WEIGHT: u32 = tuning::COUNTER_MAX_USES * ONE_USE;

/// What is being counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Usage {
    /// A page of the notch that was opened while an app was in front.
    Page,
    /// A format that files coming from an app were converted to.
    Format,
}

impl Usage {
    const ALL: [Self; 2] = [Self::Page, Self::Format];

    /// The name of this kind in exports. Never change one.
    const fn tag(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Format => "format",
        }
    }

    /// The heading of this kind on the Privacy page.
    pub const fn title(self) -> Text {
        match self {
            Self::Page => Text::CountersPages,
            Self::Format => Text::CountersFormats,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    app: String,
    usage: Usage,
    name: String,
}

/// How often something was used, as shown on the Privacy page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub name: String,
    /// Recent uses, rounded. Old ones count for less.
    pub uses: u32,
}

/// Everything that is remembered about one app, most used first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppUsage {
    pub app: String,
    pub pages: Vec<Used>,
    pub formats: Vec<Used>,
}

/// The habits the notch has learned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    weights: BTreeMap<Key, u32>,
    /// Decay has been applied up to this moment.
    decayed_to_ms: u64,
}

impl Counters {
    /// What the Privacy page says when nothing has been learned.
    pub const EMPTY: Text = Text::CountersEmpty;

    /// Counts one use of `name` while the app `process` was in front. A
    /// name that cannot be remembered is not counted; see [`app::name`].
    pub fn record(&mut self, usage: Usage, process: &str, name: &str, now_ms: u64) {
        let (Some(app), Some(name)) = (app::key(process), app::name(name)) else {
            return;
        };
        self.decay(now_ms);
        let key = Key { app, usage, name };
        let weight = self.weights.entry(key.clone()).or_insert(0);
        *weight = weight.saturating_add(ONE_USE).min(MAX_WEIGHT);
        self.make_room(Some(&key));
    }

    /// The one page or format this app clearly prefers, once that has been
    /// seen often enough to be a habit. `None` while there is no clear one.
    pub fn favourite(&self, usage: Usage, process: &str) -> Option<&str> {
        let app = app::key(process)?;
        let mut used: Vec<(&str, u32)> = self.used(&app, usage).collect();
        used.sort_by_key(|(_, weight)| Reverse(*weight));
        let (name, weight) = *used.first()?;
        let runner_up = used.get(1).map_or(0, |(_, weight)| *weight);
        let often = weight >= tuning::COUNTER_LEARNED_USES * ONE_USE;
        let clear = u64::from(weight) * 100
            >= u64::from(runner_up) * u64::from(tuning::COUNTER_LEAD_PERCENT);
        (often && clear).then_some(name)
    }

    /// `candidates` with the ones this app uses most first. What the app
    /// never used keeps the order it came in.
    pub fn ranked<'a>(&self, usage: Usage, process: &str, candidates: &[&'a str]) -> Vec<&'a str> {
        let mut ranked = candidates.to_vec();
        if let Some(app) = app::key(process) {
            ranked.sort_by_cached_key(|candidate| Reverse(self.weight(&app, usage, candidate)));
        }
        ranked
    }

    /// Lets old habits fade. Counting does this by itself; call it before
    /// showing or saving the counters after a long time without use.
    pub fn decay(&mut self, now_ms: u64) {
        if self.weights.is_empty() {
            self.decayed_to_ms = now_ms;
            return;
        }
        // Whole days only: a clock that was set back fades nothing, and a
        // busy day does not rewrite every weight with each use.
        let days = now_ms.saturating_sub(self.decayed_to_ms) / DAY_MS;
        if days == 0 {
            return;
        }
        let half_lives = days as f64 / f64::from(tuning::COUNTER_HALF_LIFE_DAYS);
        let factor = 0.5_f64.powf(half_lives);
        self.weights.retain(|_, weight| {
            *weight = (f64::from(*weight) * factor).round() as u32;
            *weight >= tuning::COUNTER_FORGET_BELOW_MILLI
        });
        self.decayed_to_ms += days * DAY_MS;
    }

    /// Everything that is remembered, app by app, for the Privacy page.
    pub fn summary(&self) -> Vec<AppUsage> {
        let mut apps: Vec<AppUsage> = Vec::new();
        for (key, weight) in &self.weights {
            if apps.last().is_none_or(|last| last.app != key.app) {
                apps.push(AppUsage {
                    app: key.app.clone(),
                    pages: Vec::new(),
                    formats: Vec::new(),
                });
            }
            let Some(entry) = apps.last_mut() else {
                continue;
            };
            let used = Used {
                name: key.name.clone(),
                uses: whole_uses(*weight),
            };
            match key.usage {
                Usage::Page => entry.pages.push(used),
                Usage::Format => entry.formats.push(used),
            }
        }
        for entry in &mut apps {
            entry.pages.sort_by_key(|used| Reverse(used.uses));
            entry.formats.sort_by_key(|used| Reverse(used.uses));
        }
        apps
    }

    pub fn is_empty(&self) -> bool {
        self.weights.is_empty()
    }

    /// Forgets everything.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Everything as text, for storage. See [`Counters::import`].
    ///
    /// ```text
    /// notch-counters<TAB>1
    /// decayed-to<TAB><milliseconds since the Unix epoch>
    /// page<TAB><app><TAB><page><TAB><thousandths of a use>
    /// format<TAB><app><TAB><format><TAB><thousandths of a use>
    /// ```
    pub fn export(&self) -> String {
        let mut writer = records::Writer::new(KIND, VERSION);
        writer.record(&[DECAYED_TO, &self.decayed_to_ms.to_string()]);
        for (key, weight) in &self.weights {
            let weight = weight.to_string();
            writer.record(&[key.usage.tag(), &key.app, &key.name, &weight]);
        }
        writer.finish()
    }

    /// Reads back what [`Counters::export`] wrote.
    pub fn import(text: &str) -> Result<Self, ImportError> {
        let mut counters = Self::default();
        for record in records::read(text, KIND, VERSION)? {
            let bad = ImportError::BadLine(record.line);
            match record.fields.as_slice() {
                [DECAYED_TO, moment] => {
                    counters.decayed_to_ms = moment.parse().map_err(|_| bad)?;
                }
                [tag, owner, name, weight] => {
                    let usage = Usage::ALL.into_iter().find(|usage| usage.tag() == *tag);
                    let key = Key {
                        app: app::name(owner).ok_or(bad)?,
                        usage: usage.ok_or(bad)?,
                        name: app::name(name).ok_or(bad)?,
                    };
                    let weight: u32 = weight.parse().map_err(|_| bad)?;
                    if weight > 0 {
                        counters.weights.insert(key, weight.min(MAX_WEIGHT));
                        counters.make_room(None);
                    }
                }
                _ => return Err(bad),
            }
        }
        Ok(counters)
    }

    fn used(&self, app: &str, usage: Usage) -> impl Iterator<Item = (&str, u32)> {
        self.weights
            .iter()
            .filter(move |(key, _)| key.app == app && key.usage == usage)
            .map(|(key, weight)| (key.name.as_str(), *weight))
    }

    fn weight(&self, app: &str, usage: Usage, name: &str) -> u32 {
        let Some(name) = app::name(name) else {
            return 0;
        };
        let key = Key {
            app: app.to_owned(),
            usage,
            name,
        };
        self.weights.get(&key).copied().unwrap_or(0)
    }

    /// Keeps the memory small: the weakest habit makes room, but never
    /// `keep`, the one that was just counted.
    fn make_room(&mut self, keep: Option<&Key>) {
        while self.weights.len() > tuning::COUNTER_MAX_ENTRIES {
            let weakest = self
                .weights
                .iter()
                .filter(|(key, _)| Some(*key) != keep)
                .min_by_key(|(_, weight)| **weight)
                .map(|(key, _)| key.clone());
            let Some(key) = weakest else { break };
            self.weights.remove(&key);
        }
    }
}

/// A weight as the number of uses a person would call it.
fn whole_uses(weight: u32) -> u32 {
    ((weight + ONE_USE / 2) / ONE_USE).max(1)
}
