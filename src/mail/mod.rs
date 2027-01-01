//! Mail that is read and never written: the newest messages of an inbox
//! and the text of one of them.
//!
//! - [`account`]: the accounts of the user and the file they are kept in.
//! - [`imap`]: the talk with a server, as a state machine that is given
//!   bytes and gives bytes. It knows no network.
//! - [`mime`]: what is in a message: its parts, encodings and words.
//! - [`body`]: the text of a message with its links, as the page shows it.
//!   Nothing in it opens or fetches anything.
//!
//! Messages are kept in memory only. What a server sends is bounded by
//! the limits in [`theme::mail`](crate::theme::mail).

pub mod account;
pub mod body;
mod charset;
mod html;
pub mod imap;
pub mod mime;
pub mod port;

pub use imap::{Failure, Summary};

/// One message: the number of its account, and the one its server gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MailKey {
    pub account: u32,
    pub uid: u32,
}
