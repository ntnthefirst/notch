//! Just enough HTTP/1.1 for one phone page: a request head parser with hard
//! limits and a writer for response heads. One request per connection, a
//! body only with a stated length, and a short status for everything else.

mod percent;
mod request;
mod response;

#[cfg(test)]
mod tests;

pub use percent::{decode as percent_decode, encode as percent_encode};
pub use request::{Head, Limits, Method, Parsed, parse_head};
pub use response::{Reply, Status};
