//! The real opener: the shell of Windows.

use std::path::Path;

use super::{Kind, NotOpened, Opener};
use crate::net::HttpsUrl;
use crate::notifications::OpenError;
use crate::platform::com::{Apartment, Threading};
use crate::platform::{app_launch, shell_open};

/// Opens things on this PC. Making it opens nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemOpener;

/// Runs `open` with COM on the calling thread, which parts of the shell
/// need to open something.
fn with_com(kind: Kind, open: impl FnOnce() -> Result<(), OpenError>) -> Result<(), NotOpened> {
    let apartment = Apartment::enter(Threading::Single);
    let outcome = match apartment {
        Ok(_apartment) => open(),
        Err(error) => Err(OpenError::Failed(error.code().0)),
    };
    outcome.map_err(|reason| NotOpened { kind, reason })
}

impl Opener for SystemOpener {
    fn app(&self, id: &str) -> Result<(), NotOpened> {
        with_com(Kind::App, || app_launch::open_app(id))
    }

    fn file(&self, path: &Path) -> Result<(), NotOpened> {
        with_com(Kind::File, || shell_open::open_file(path))
    }

    fn link(&self, url: &HttpsUrl) -> Result<(), NotOpened> {
        with_com(Kind::Link, || shell_open::open_link(url))
    }
}
