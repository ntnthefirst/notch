//! Writing a result without ever touching what is already there.
//!
//! A result is written under a `.part` name that was claimed here, so it
//! is certain to be ours, and it gets its real name only once it is
//! complete. That real name is one nothing else has. Whatever stops the
//! work, only the part is removed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::plan::numbered;
use crate::platform::files::rename_to_free_name;
use crate::strings::Text;
use crate::theme::convert::{NAME_ATTEMPTS, PART_SUFFIX, RENAME_PAUSE, RENAME_TRIES};

#[cfg(test)]
mod tests;

/// The folder a file sits in and its name without the extension: where
/// its conversion is written and what that is called. A folder keeps its
/// whole name. `None` for something without a name, such as a drive.
pub fn place(path: &Path) -> Option<(PathBuf, String)> {
    let folder = path.parent()?.to_path_buf();
    let stem = if path.is_dir() {
        path.file_name()?
    } else {
        path.file_stem()?
    };
    Some((folder, stem.to_string_lossy().into_owned()))
}

/// A file in the making. Dropped before [`PartFile::keep`], it removes
/// itself.
#[derive(Debug)]
pub struct PartFile {
    part: PathBuf,
    name: Name,
    kept: bool,
}

impl PartFile {
    /// Claims a new, empty file in `folder` to write the result to.
    pub fn create(folder: &Path, stem: &str, extension: &str) -> io::Result<Self> {
        let name = Name::new(folder, stem, extension);
        let new_file = |path: &Path| {
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true).open(path).map(drop)
        };
        let part = name.claim(new_file)?;
        let kept = false;
        Ok(Self { part, name, kept })
    }

    /// Where to write. The file exists and is empty.
    pub fn path(&self) -> &Path {
        &self.part
    }

    /// Fills the part with a result that another program wrote somewhere
    /// else, because it would not write under the name of a part.
    pub fn fill_from(&self, made: &Path) -> Result<(), Text> {
        copy(made, &self.part)
    }

    /// Gives the finished file its real name and returns it.
    pub fn keep(mut self) -> io::Result<PathBuf> {
        let settled = self.name.settle(&self.part)?;
        self.kept = true;
        Ok(settled)
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        if !self.kept {
            let _ = fs::remove_file(&self.part);
        }
    }
}

/// A folder of results in the making, for a conversion that ends in
/// several files. Dropped before [`PartFolder::keep`], it removes the
/// files it handed out and then itself.
#[derive(Debug)]
pub struct PartFolder {
    part: PathBuf,
    name: Name,
    files: Vec<PathBuf>,
    kept: bool,
}

impl PartFolder {
    /// Claims a new, empty folder in `folder`.
    pub fn create(folder: &Path, stem: &str) -> io::Result<Self> {
        let name = Name::new(folder, stem, "");
        let part = name.claim(|path| fs::create_dir(path))?;
        let (files, kept) = (Vec::new(), false);
        Ok(Self {
            part,
            name,
            files,
            kept,
        })
    }

    /// Where to write the file with this name. Nothing is created yet.
    pub fn file(&mut self, name: &str) -> PathBuf {
        let path = self.part.join(name);
        self.files.push(path.clone());
        path
    }

    /// Gives the finished folder its real name and returns it.
    pub fn keep(mut self) -> io::Result<PathBuf> {
        let settled = self.name.settle(&self.part)?;
        self.kept = true;
        Ok(settled)
    }
}

impl Drop for PartFolder {
    fn drop(&mut self) {
        if self.kept {
            return;
        }
        for file in &self.files {
            let _ = fs::remove_file(file);
        }
        // Only an empty folder goes: anything in it that is not ours
        // stays, and the folder with it.
        let _ = fs::remove_dir(&self.part);
    }
}

/// Copies a file, with the sentence for when that does not work.
pub(super) fn copy(from: &Path, to: &Path) -> Result<(), Text> {
    // The Windows codes for a disk that is full.
    const FULL: [i32; 2] = [112, 39];
    let full = |error: &io::Error| {
        error
            .raw_os_error()
            .is_some_and(|code| FULL.contains(&code))
    };
    match fs::copy(from, to) {
        Ok(_) => Ok(()),
        Err(error) if full(&error) => Err(Text::ConvertDiskFull),
        Err(_) => Err(Text::ConvertCannotWrite),
    }
}

/// The name a result should get, and the folder it goes in.
#[derive(Debug)]
struct Name {
    folder: PathBuf,
    stem: String,
    extension: String,
}

impl Name {
    fn new(folder: &Path, stem: &str, extension: &str) -> Self {
        Self {
            folder: folder.to_path_buf(),
            stem: stem.to_owned(),
            extension: extension.to_owned(),
        }
    }

    fn candidates(&self) -> impl Iterator<Item = String> + '_ {
        (1..=NAME_ATTEMPTS).map(|attempt| numbered(&self.stem, &self.extension, attempt))
    }

    /// Makes something new under the first part name that is free, and
    /// returns where it is. `make` must fail when the name is taken.
    fn claim(&self, make: impl Fn(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
        for name in self.candidates() {
            // The part is named after the name it will most likely get.
            if self.folder.join(&name).exists() {
                continue;
            }
            let part = self.folder.join(format!("{name}{PART_SUFFIX}"));
            match make(&part) {
                Ok(()) => return Ok(part),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    /// Moves the part to the first real name that is free.
    fn settle(&self, part: &Path) -> io::Result<PathBuf> {
        for name in self.candidates() {
            let settled = self.folder.join(name);
            match rename_patiently(part, &settled) {
                Ok(()) => return Ok(settled),
                // Someone took the name in the meantime. Theirs stays.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}

/// A virus scanner may hold a file for a moment right after it was
/// written. That is no reason to throw the result away.
fn rename_patiently(from: &Path, to: &Path) -> io::Result<()> {
    // The Windows codes for "access denied" and "in use by someone else".
    const HELD: [i32; 2] = [5, 32];
    let held = |error: &io::Error| {
        error
            .raw_os_error()
            .is_some_and(|code| HELD.contains(&code))
    };
    let mut tries = 1;
    loop {
        match rename_to_free_name(from, to) {
            Err(error) if held(&error) && tries < RENAME_TRIES => {
                tries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            result => return result,
        }
    }
}
