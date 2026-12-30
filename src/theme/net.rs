//! Limits that hold for every request the app sends out, whoever asks.

/// Longest address the app will contact, in characters.
pub const URL_MAX_CHARS: usize = 2_048;
/// How often a server may send a request on to another address.
pub const REDIRECTS_MAX: usize = 3;
