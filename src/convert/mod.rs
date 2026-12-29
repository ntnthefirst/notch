//! Conversions: turning files into other files.
//!
//! [`plan`] says what a set of files can become. A [`job::Job`] then runs
//! one [`job::Engine`] on a thread of its own, with progress and cancel.
//!
//! One rule stands above all others here: a file of the user is never
//! overwritten or deleted. Every result is a new file beside the
//! original, written through [`output`] under a `.part` name and given
//! its real name only once it is complete.

pub mod format;
pub mod job;
pub mod output;
pub mod plan;
pub mod zip;
