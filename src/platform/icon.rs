//! Icons loaded from the resources of a program file.

use windows::Win32::Foundation::{E_INVALIDARG, HINSTANCE};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW,
};
use windows::core::{Error, PCWSTR, Result};

use super::module::Module;

/// An icon that is given back to Windows when the value is dropped. Keep
/// it alive for as long as a window or the tray shows it.
pub struct Icon(HICON);

impl Icon {
    /// Loads icon number `id` from `module` at `side` pixels. Windows
    /// takes the stored picture of that size, or scales the nearest one.
    pub fn load(module: &Module, id: u16, side: u32) -> Result<Self> {
        let side = i32::try_from(side).map_err(|_| Error::from(E_INVALIDARG))?;
        // A resource number travels in place of a name, as a pointer whose
        // value is the number.
        let name = PCWSTR(usize::from(id) as *const u16);
        // SAFETY: the module handle is valid for as long as `module`
        // lives, and the name is a resource number, which the call never
        // reads as a pointer.
        let handle = unsafe {
            LoadImageW(
                HINSTANCE::from(module.raw()),
                name,
                IMAGE_ICON,
                side,
                side,
                LR_DEFAULTCOLOR,
            )
        }?;
        Ok(Self(HICON(handle.0)))
    }

    /// The handle, for the Windows calls that show an icon.
    pub fn raw(&self) -> HICON {
        self.0
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: the handle came from `LoadImageW` without the shared
        // flag, so this value owns it, and it is not used after this.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}
