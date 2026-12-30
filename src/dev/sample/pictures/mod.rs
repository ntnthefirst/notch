//! Pictures painted in code: album covers, a stand-in for a camera, and
//! what a file or a copied picture looks like when it is small.
//!
//! Nothing is loaded and nothing is downloaded. Every picture comes from
//! a number, and the same number gives the same bytes on every run and on
//! every PC, so that two renders of a scene can be compared.

mod covers;
mod paint;
mod stills;

pub use covers::{COVERS, cover};
pub use stills::{camera, chart, page, window};
