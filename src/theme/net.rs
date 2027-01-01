//! Limits that hold for every request the app sends out, whoever asks.

/// Longest address the app will contact, in characters.
pub const URL_MAX_CHARS: usize = 2_048;
/// How often a server may send a request on to another address.
pub const REDIRECTS_MAX: usize = 3;
/// Longest value of a header the app sends along, in characters.
pub const HEADER_VALUE_MAX_CHARS: usize = 512;
/// The same for a request to a server the user has an account with, where
/// a header can hold a name and a password.
pub const CALL_HEADER_MAX_CHARS: usize = 2_048;
