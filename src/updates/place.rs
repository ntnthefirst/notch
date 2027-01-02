//! Putting a new program in the place of this one.
//!
//! Windows does not let anybody replace or remove a program that runs, but
//! it can be renamed. So this program steps aside to a name of its own and
//! the new one takes the name that is free. Nothing is ever written over.
//! When the second step fails the first is undone.
//!
//! Between the two steps, two calls behind each other, there is no program
//! at the path. A PC that loses its power right there has only the old one,
//! under its other name. Nothing a program can do takes that away.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{fs, io, thread};

use super::Trouble;
use crate::hex;
use crate::platform::files::rename_to_free_name;
use crate::platform::held_file::HeldFile;
use crate::platform::random;
use crate::theme::updates::{PUT_BACK_PAUSE, PUT_BACK_TRIES};

/// What stands behind the name of the program, before the random part.
const NEW: &str = ".update-";
const OLD: &str = ".old-";
/// Bytes in the random part. It makes the names free, and nobody else's.
const RANDOM_BYTES: usize = 8;

/// The names of the two files an update needs, beside the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// Where the new version is written before it gets its place.
    pub new: PathBuf,
    /// Where the version that runs steps aside to.
    pub old: PathBuf,
}

impl Names {
    /// Two names that were never used before.
    pub fn beside(program: &Path) -> io::Result<Self> {
        let mut bytes = [0_u8; RANDOM_BYTES];
        random::fill(&mut bytes).map_err(|_| io::ErrorKind::Other)?;
        let random = hex::encode(&bytes);
        let name = program.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let with = |mark: &str| {
            let mut name = name.to_os_string();
            name.push(mark);
            name.push(&random);
            program.with_file_name(name)
        };
        Ok(Self {
            new: with(NEW),
            old: with(OLD),
        })
    }
}

/// A new version that stands in the place of the one that runs.
#[derive(Debug)]
pub struct Placed {
    program: PathBuf,
    names: Names,
}

/// Gives the program at `program` another name and `new` its name. When
/// that does not work out, everything is as it was.
pub fn swap(program: &Path, names: Names, new: HeldFile) -> Result<Placed, Trouble> {
    swap_with(program, names, |program| new.settle(program))
}

fn swap_with(
    program: &Path,
    names: Names,
    settle: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<Placed, Trouble> {
    rename_to_free_name(program, &names.old).map_err(|error| match error.kind() {
        io::ErrorKind::PermissionDenied => Trouble::NoAccess,
        _ => Trouble::NotPlaced,
    })?;
    let placed = Placed {
        program: program.to_path_buf(),
        names,
    };
    if settle(program).is_err() {
        placed.old_back();
        return Err(Trouble::NotPlaced);
    }
    Ok(placed)
}

impl Placed {
    /// Where both versions have their name, one after the other.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Takes the new version away and gives the old one its name back. It
    /// must not run any more. Says whether the old one is where it was.
    pub fn undo(self) -> bool {
        // It gets its first name again. Removed at the path itself, it
        // would leave the name taken for as long as a scanner has it open.
        let aside = patiently(|| rename_to_free_name(&self.program, &self.names.new));
        // Should it be gone already, then the name is free.
        let back = (aside || !self.program.exists()) && self.old_back();
        let _ = fs::remove_file(&self.names.new);
        back
    }

    fn old_back(&self) -> bool {
        patiently(|| rename_to_free_name(&self.names.old, &self.program))
    }
}

/// Tries something that another program can be in the way of for a moment.
fn patiently(mut act: impl FnMut() -> io::Result<()>) -> bool {
    for _ in 0..PUT_BACK_TRIES {
        match act() {
            Ok(()) => return true,
            // Waiting changes nothing about these.
            Err(error) if error.kind() == io::ErrorKind::NotFound => return false,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return false,
            Err(_) => thread::sleep(PUT_BACK_PAUSE),
        }
    }
    false
}

/// Removes what earlier updates left beside the program: an old version
/// once the new one runs, and a download that was broken off. Only files
/// with a name made here, and one that is in use stays for the next time.
pub fn tidy(program: &Path) {
    let (Some(folder), Some(name)) = (program.parent(), program.file_name()) else {
        return;
    };
    let Ok(files) = fs::read_dir(folder) else {
        return;
    };
    for file in files.flatten() {
        let is_file = file.file_type().is_ok_and(|kind| kind.is_file());
        if is_file && is_leftover(&file.file_name(), name) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// Whether [`Names::beside`] could have made this name.
fn is_leftover(file: &OsStr, program: &OsStr) -> bool {
    let (Some(file), Some(program)) = (file.to_str(), program.to_str()) else {
        return false;
    };
    let Some(rest) = file.strip_prefix(program) else {
        return false;
    };
    let random = [NEW, OLD].iter().find_map(|mark| rest.strip_prefix(mark));
    random.is_some_and(|random| {
        let is_digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        random.len() == 2 * RANDOM_BYTES && random.bytes().all(is_digit)
    })
}

#[cfg(test)]
mod tests;
