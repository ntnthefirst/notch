//! The icon of an app, as the shell draws it.
//!
//! The shell gives the icon of a program file, of a shortcut, and of an
//! app in its apps folder, which is where packaged apps keep the logo of
//! their package. All of it through documented calls that only read: no
//! file is opened for writing and no program is started. For a package
//! that is known by its family name only, its apps are looked up first.

use std::thread;
use std::time::Instant;

use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, SIZE};
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::core::{Error, HRESULT, HSTRING, Result};

use super::app_packages;
use super::bitmap::Bitmap;
use super::com::{Apartment, Threading};
use crate::appicons::gray::Picture;
use crate::appicons::system::{Fetch, Source, Wanted};
use crate::notifications::launch;
use crate::theme::appicons::{ICON_PENDING_LIMIT, ICON_PENDING_PAUSE, ICON_SIDE_MAX};

/// "The data is not there yet", which the crate does not name.
const E_PENDING: HRESULT = HRESULT(0x8000_000A_u32 as i32);

/// Gets icons from the shell. It belongs to the thread that made it.
pub struct ShellIcons {
    /// `None` when COM could not be entered. Nothing is found then.
    com: Option<Apartment>,
}

impl ShellIcons {
    /// Enters COM on the current thread, for as long as the value lives.
    pub fn new() -> Self {
        Self {
            com: Apartment::enter(Threading::Single).ok(),
        }
    }

    /// The icon of the shell item called `name`, in colour, to fit a
    /// square of `side` pixels.
    pub fn icon(&self, name: &str, side: u32) -> Result<Picture> {
        if self.com.is_none() {
            return Err(Error::from(E_FAIL));
        }
        // To the shell an empty name is the desktop, which is no app.
        if name.trim().is_empty() {
            return Err(invalid());
        }
        let side = i32::try_from(side.clamp(1, ICON_SIDE_MAX)).map_err(|_| invalid())?;
        let name = HSTRING::from(name);
        // SAFETY: COM is entered on this thread for as long as `self`
        // lives. `name` ends with a zero and outlives the call, and no
        // bind context is a valid argument.
        let item: IShellItemImageFactory =
            unsafe { SHCreateItemFromParsingName(&name, None::<&IBindCtx>) }?;
        let size = SIZE { cx: side, cy: side };
        // SAFETY: `item` is a live COM object. Asking for the icon only
        // keeps the shell from reading the content of a file to draw a
        // preview of it.
        let handle = once_it_is_there(|| unsafe { item.GetImage(size, SIIGBF_ICONONLY) })?;
        // SAFETY: the shell hands the bitmap over to the caller, who has
        // to delete it. It is selected into no device context.
        let bitmap = unsafe { Bitmap::owning(handle) };
        let (width, height, bgra) = bitmap.to_bgra()?;
        // The shell is asked for no more than the largest icon, so more
        // is not an icon.
        if width.max(height) > ICON_SIDE_MAX {
            return Err(invalid());
        }
        Picture::from_icon(width, height, bgra).ok_or_else(invalid)
    }
}

impl Default for ShellIcons {
    fn default() -> Self {
        Self::new()
    }
}

impl Fetch for ShellIcons {
    fn fetch(&mut self, wanted: &Wanted) -> Option<Picture> {
        match &wanted.source {
            Source::Shell(name) => self.icon(name, wanted.side).ok(),
            Source::Family(family) => app_packages::app_ids(family)
                .iter()
                .filter_map(|id| launch::shell_name(id))
                .find_map(|name| self.icon(&name, wanted.side).ok()),
        }
    }
}

/// Asks again for as long as the answer is that it is still to come, and
/// gives up after a short while. It sleeps in between, so it belongs on a
/// worker thread.
fn once_it_is_there<T>(mut ask: impl FnMut() -> Result<T>) -> Result<T> {
    let deadline = Instant::now() + ICON_PENDING_LIMIT;
    loop {
        match ask() {
            Err(error) if error.code() == E_PENDING && Instant::now() < deadline => {
                thread::sleep(ICON_PENDING_PAUSE);
            }
            answer => return answer,
        }
    }
}

fn invalid() -> Error {
    Error::from(E_INVALIDARG)
}

// The shell itself is not asked here: tests stay away from what this PC
// has installed.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_that_is_still_to_come_is_asked_for_again() {
        let mut asked = 0;
        let answer = once_it_is_there(|| {
            asked += 1;
            if asked < 3 {
                Err(Error::from(E_PENDING))
            } else {
                Ok(asked)
            }
        });
        assert_eq!(answer, Ok(3));
    }

    #[test]
    fn an_answer_that_never_comes_is_given_up_on() {
        let started = Instant::now();
        let answer = once_it_is_there::<()>(|| Err(E_PENDING.into()));
        assert_eq!(answer.map_err(|error| error.code()), Err(E_PENDING));
        assert!(started.elapsed() >= ICON_PENDING_LIMIT);
    }

    #[test]
    fn another_failure_is_not_asked_about_twice() {
        let mut asked = 0;
        let answer = once_it_is_there::<()>(|| {
            asked += 1;
            Err(E_FAIL.into())
        });
        assert!(answer.is_err());
        assert_eq!(asked, 1);
    }
}
