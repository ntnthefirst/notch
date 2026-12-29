//! The clipboard page's logic: what may be recorded, what an item is, how
//! it is found again and what a paste puts back.
//!
//! Everything here is plain data and pure functions. Listening to the
//! clipboard and writing to it belong to the Windows side, which hands in
//! what it saw and carries out what comes back.
//!
//! The history lives in memory only: no type here can be written to disk.
//! Types that hold clipboard text keep it out of their `Debug` output, so
//! content cannot reach a log or an error message by accident.

pub mod calc;
pub mod classify;
pub mod privacy;
