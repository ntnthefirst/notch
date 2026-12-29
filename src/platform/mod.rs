//! Safe wrappers around the Windows calls the app needs. Unsafe code stays
//! in here and in [`crate::render`], behind functions that cannot be misused.

pub mod com;
pub mod folders;
pub mod instance;
pub mod locale;
