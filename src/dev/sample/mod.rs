//! Sample data for the scenes: every page filled with believable content
//! that is the same on every run.
//!
//! Everything in here is made up. The people, the company, the projects,
//! the songs and the files do not exist, addresses end in `example.com`,
//! and every picture is painted in code by [`pictures`]. Real product
//! names stand only where the product is what a page shows: the app a
//! notification came from, the tool of an AI session.
//!
//! Each feature has a module of its own that fills the feature's real
//! model through the same calls the app makes. A sample exists per
//! [`State`] and per language, and all of them agree on one [`Moment`].
//! [`Samples`] lists them, so a scene can be drawn for each one.

pub mod moment;
pub mod pictures;

pub use moment::Moment;
