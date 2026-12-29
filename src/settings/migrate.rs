//! Bringing an older settings file up to date.
//!
//! The file carries a `version`. Each step rewrites the raw file from one
//! version to the next, and a file runs through every step it has not had
//! yet. Steps work on the raw JSON, before anything is read into settings,
//! and must leave alone whatever they do not recognise.
//!
//! A new setting needs no step: a missing key reads as its default and an
//! unknown key is carried along. A step is only for moving or renaming
//! something an earlier version wrote.

use crate::json::{Object, Value};

/// The key that holds the version of the file.
const VERSION_KEY: &str = "version";

/// Rewrites a settings file from one version to the next.
pub(super) type Step = fn(&mut Object);

/// The steps so far: `STEPS[n]` takes a file from version `n + 1` to
/// version `n + 2`. The format has not changed since the first version.
pub(super) const STEPS: &[Step] = &[];

/// The version of the settings file this build reads and writes.
pub const CURRENT_VERSION: u32 = version_after(STEPS);

const fn version_after(steps: &[Step]) -> u32 {
    steps.len() as u32 + 1
}

/// Runs the steps `file` has not had yet and stamps it with the version
/// they lead to.
///
/// A file from a newer build is left as it is, version included: this
/// build reads what it understands, and the newer build will not mistake
/// the file for an old one later.
pub(super) fn run(file: &mut Object, steps: &[Step]) {
    let newest = version_after(steps);
    let found = version_of(file);
    if found > u64::from(newest) {
        return;
    }
    let done = usize::try_from(found - 1).unwrap_or(usize::MAX);
    for step in steps.iter().skip(done) {
        step(file);
    }
    file.insert(VERSION_KEY, newest);
}

/// The version a file says it has. Without a usable version it is taken
/// for the first: that is what a file written by hand looks like, and
/// steps cope with keys that are not there.
fn version_of(file: &Object) -> u64 {
    file.get(VERSION_KEY)
        .and_then(Value::as_u64)
        .filter(|version| *version >= 1)
        .unwrap_or(1)
}

#[cfg(test)]
mod tests;
