//! The icon of an app, as the shell draws it.
//!
//! The shell gives the icon of a program file, of a shortcut, and of an
//! app in its apps folder, which is where packaged apps keep the logo of
//! their package. All of it through documented calls that only read: no
//! file is opened for writing and no program is started. For a package
//! that is known by its family name only, its apps are looked up first.

use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, SIZE};
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::core::{Error, HSTRING, Result};

use super::app_packages;
use super::bitmap::Bitmap;
use super::com::{Apartment, Threading};
use crate::appicons::gray::Picture;
use crate::appicons::system::{Fetch, Source, Wanted};
use crate::notifications::launch;
use crate::theme::appicons::ICON_SIDE_MAX;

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
        let handle = unsafe { item.GetImage(size, SIIGBF_ICONONLY) }?;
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

fn invalid() -> Error {
    Error::from(E_INVALIDARG)
}
