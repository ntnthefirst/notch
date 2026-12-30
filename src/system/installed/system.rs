//! The real list: the apps folder of the shell.

use windows::core::Error;

use super::{App, Installed, Unlisted};
use crate::platform::apps;
use crate::platform::com::{Apartment, Threading};

/// The apps of this PC. Making it asks nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemInstalled;

impl Installed for SystemInstalled {
    fn list(&self) -> Result<Vec<App>, Unlisted> {
        let unlisted = |error: Error| Unlisted(error.code().0);
        let _apartment = Apartment::enter(Threading::Single).map_err(unlisted)?;
        apps::list().map_err(unlisted)
    }
}
