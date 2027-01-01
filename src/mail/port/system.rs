//! The connections of Windows.

use super::{Dial, Hear, Wire};
use crate::mail::Failure;
use crate::platform::tls_stream::TlsStream;
use crate::theme::mail::PORT;

/// Connects through [`TlsStream`], always encrypted.
pub struct SystemDial;

impl Dial for SystemDial {
    fn dial(&self, host: &str, hear: Hear) -> Result<Box<dyn Wire>, Failure> {
        Ok(Box::new(TlsStream::connect(host, PORT, hear)?))
    }
}
