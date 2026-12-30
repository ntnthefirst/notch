//! Well-known folders of the signed-in user.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Foundation::MAX_PATH;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::{GUID, Result};

/// The per-user, per-machine application data folder.
pub fn local_app_data() -> Result<PathBuf> {
    known(&FOLDERID_LocalAppData)
}

/// The folder where the browser of the user puts what it downloads,
/// wherever the user moved it to.
pub fn downloads() -> Result<PathBuf> {
    known(&FOLDERID_Downloads)
}

fn known(folder: &GUID) -> Result<PathBuf> {
    // SAFETY: `folder` points to a valid GUID and no token means "this
    // user".
    let raw = unsafe { SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None) }?;
    // SAFETY: on success `raw` points to a null-terminated string that we
    // own. It is copied here and freed just below, and not used after.
    let path = PathBuf::from(OsString::from_wide(unsafe { raw.as_wide() }));
    // SAFETY: the shell allocated `raw` with the COM task allocator and
    // hands ownership to the caller.
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    Ok(path)
}

/// The folder with the programs that ship with Windows, such as
/// `tar.exe`. `None` when Windows will not say where it is.
pub fn system() -> Option<PathBuf> {
    let mut buffer = [0_u16; MAX_PATH as usize];
    // SAFETY: the buffer is valid for writing for its whole length.
    let length = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    // Zero is a failure, and a length beyond the buffer is the size that
    // would have been needed.
    let path = buffer.get(..length).filter(|path| !path.is_empty())?;
    Some(PathBuf::from(OsString::from_wide(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_folder_is_an_absolute_existing_folder() {
        let folder = system().unwrap();
        assert!(folder.is_absolute());
        assert!(folder.is_dir());
    }

    #[test]
    fn local_app_data_is_an_absolute_existing_folder() {
        let folder = local_app_data().unwrap();
        assert!(folder.is_absolute());
        assert!(folder.is_dir());
    }

    #[test]
    fn downloads_is_an_absolute_folder_of_its_own() {
        let folder = downloads().unwrap();
        assert!(folder.is_absolute());
        assert_ne!(folder, local_app_data().unwrap());
    }
}
