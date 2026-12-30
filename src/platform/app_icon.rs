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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A program that is part of every Windows.
    fn explorer() -> String {
        let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap();
        windows.join("explorer.exe").to_str().unwrap().to_owned()
    }

    #[test]
    fn a_program_of_windows_has_an_icon_of_the_asked_size() {
        let shell = ShellIcons::new();
        for side in [16, 24, 48] {
            let icon = shell.icon(&explorer(), side).unwrap();
            assert_eq!((icon.width, icon.height), (side, side));
            assert!(!icon.is_blank());
        }
    }

    #[test]
    fn the_pixels_of_an_icon_are_scaled_by_their_alpha() {
        let shell = ShellIcons::new();
        // Sizes that Windows keeps and sizes it has to make.
        for side in [14, 16, 32, 45, 48] {
            let icon = shell.icon(&explorer(), side).unwrap();
            let mut seen_through = 0;
            for pixel in icon.bgra.chunks_exact(4) {
                let alpha = pixel[3];
                assert!(
                    pixel[..3].iter().all(|channel| *channel <= alpha),
                    "{pixel:?}"
                );
                seen_through += usize::from(alpha < 255);
            }
            // An icon is a shape on nothing, not a filled square.
            assert!(seen_through > 0, "{side}");
        }
    }

    #[test]
    fn reading_an_icon_leaves_the_file_as_it_was() {
        let path = explorer();
        let before = std::fs::metadata(&path).unwrap();
        ShellIcons::new().icon(&path, 32).unwrap();
        let after = std::fs::metadata(&path).unwrap();
        assert_eq!(before.len(), after.len());
        assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    }

    #[test]
    fn what_does_not_exist_has_no_icon() {
        let shell = ShellIcons::new();
        assert!(
            shell
                .icon(r"C:\Notch.UnitTest\NoSuchProgram.exe", 32)
                .is_err()
        );
        assert!(
            shell
                .icon(r"shell:AppsFolder\Notch.UnitTest.NoSuchApp", 32)
                .is_err()
        );
        assert!(shell.icon("", 32).is_err());
    }

    #[test]
    fn a_family_that_is_not_installed_has_no_icon() {
        let wanted = Wanted {
            source: Source::Family("Notch.UnitTest.NoSuchFamily_8wekyb3d8bbwe".to_owned()),
            side: 32,
        };
        assert_eq!(ShellIcons::new().fetch(&wanted), None);
    }

    /// Tolerant about what this PC has installed: it only reports. File
    /// Explorer is in the apps folder of the Windows versions this was
    /// written on, and the calculator comes as a package with most.
    #[test]
    fn apps_are_found_by_their_id_and_by_their_family() {
        let mut shell = ShellIcons::new();
        let by_id = shell.icon(r"shell:AppsFolder\Microsoft.Windows.Explorer", 32);
        println!("app icon: File Explorer by its id: {}", by_id.is_ok());
        let family = "Microsoft.WindowsCalculator_8wekyb3d8bbwe";
        let wanted = Wanted {
            source: Source::Family(family.to_owned()),
            side: 32,
        };
        let found = shell.fetch(&wanted);
        println!("app icon: calculator by its family: {}", found.is_some());
        // With no app in the package there is nothing to show.
        assert!(found.is_none() || !app_packages::app_ids(family).is_empty());
    }
}
