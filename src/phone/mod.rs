//! "To your phone": files to and from a phone over the local network,
//! through a page the phone opens by scanning a code.
//!
//! The parts that decide anything are pure and tested without a socket:
//! [`token`], [`http`], [`routes`], [`names`], [`session`], [`page`] and
//! [`address`]. Only [`server`] touches the network and the disk, and only
//! [`sharing`] starts it.

pub mod address;
pub mod http;
pub mod json;
pub mod names;
pub mod page;
pub mod routes;
pub mod server;
pub mod session;
pub mod sharing;
pub mod token;
