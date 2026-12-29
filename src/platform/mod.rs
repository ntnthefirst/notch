//! Safe wrappers around the Windows calls the app needs. Unsafe code stays
//! in here, in [`crate::render`] and in the dev tooling, behind functions
//! that cannot be misused.

pub mod com;
pub mod folders;
pub mod instance;
pub mod locale;
