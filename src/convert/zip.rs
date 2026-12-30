//! ZIP through the `tar.exe` that ships with Windows.
//!
//! That program takes its command line in the legacy code page of the PC,
//! so a name with characters outside it never reaches it intact. Such a
//! name is refused up front with a sentence, instead of ending up mangled
//! in the ZIP.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::job::{Engine, Stop, Task};
use super::output::{PartFile, place};
use crate::children::{Children, Command, Failure};
use crate::platform::codepage::fits_legacy;
use crate::platform::folders;
use crate::strings::Text;
use crate::theme::convert::{ZIP_PROGRESS_MAX, ZIP_TIMEOUT};

#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

/// Puts files and folders into one new ZIP beside the first of them.
pub struct Zip {
    inputs: Vec<PathBuf>,
    tar: Option<PathBuf>,
    children: Arc<dyn Children>,
}

impl Zip {
    pub fn new(inputs: Vec<PathBuf>, children: Arc<dyn Children>) -> Self {
        let tar = folders::system().map(|system| system.join("tar.exe"));
        Self {
            inputs,
            tar,
            children,
        }
    }
}

impl Engine for Zip {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let inputs = absolute(&self.inputs).ok_or(Text::ConvertNothing)?;
        let (home, stem) = inputs
            .first()
            .and_then(|first| place(first))
            .ok_or(Text::ConvertNothing)?;
        let tar = self.tar.as_deref().filter(|tar| tar.is_file());
        let tar = tar.ok_or(Text::ConvertNoTar)?;
        let bytes = survey(&inputs, task)?;

        let part = PartFile::create(&home, &stem, "zip").map_err(|_| Text::ConvertCannotWrite)?;
        let part_name = part.path().file_name().ok_or(Text::ConvertCannotWrite)?;
        let arguments = arguments(part_name, &home, &inputs).ok_or(Text::ConvertZipNames)?;
        let mut command = Command::new(tar).directory(&home);
        for argument in arguments {
            command = command.arg(argument);
        }
        if !command.fits() {
            return Err(Text::ConvertZipTooMany.into());
        }

        let mut progress = || {
            let written = fs::metadata(part.path()).map_or(0, |part| part.len());
            let done = written as f32 / bytes.max(1) as f32;
            task.progress(done.min(ZIP_PROGRESS_MAX));
        };
        let cancel = task.cancel_flag();
        let ran = self
            .children
            .run(&command, ZIP_TIMEOUT, cancel, &mut progress);
        match ran {
            Ok(output) if output.code == 0 => {
                let kept = part.keep().map_err(|_| Text::ConvertCannotWrite)?;
                Ok(vec![kept])
            }
            Err(Failure::Cancelled) => Err(Stop::Cancelled),
            Err(Failure::TimedOut) => Err(Text::ConvertTooSlow.into()),
            Ok(_) | Err(Failure::Failed(_)) => Err(Text::ConvertZipFailed.into()),
        }
    }
}

/// The inputs as full paths, or `None` when there are none.
fn absolute(inputs: &[PathBuf]) -> Option<Vec<PathBuf>> {
    let absolute: Option<Vec<PathBuf>> = inputs
        .iter()
        .map(|input| std::path::absolute(input).ok())
        .collect();
    absolute.filter(|inputs| !inputs.is_empty())
}

/// Adds up the bytes that go into the ZIP, for progress, and refuses the
/// lot when one name in it would not reach `tar.exe` intact.
fn survey(inputs: &[PathBuf], task: &Task) -> Result<u64, Stop> {
    let mut bytes = 0;
    let mut waiting: Vec<PathBuf> = inputs.to_vec();
    while let Some(path) = waiting.pop() {
        task.check()?;
        if !path.file_name().is_some_and(fits_legacy) {
            return Err(Text::ConvertZipNames.into());
        }
        // What cannot be read here is left for tar to report.
        let Ok(about) = fs::symlink_metadata(&path) else {
            continue;
        };
        if about.is_dir() {
            let entries = fs::read_dir(&path).into_iter().flatten().flatten();
            waiting.extend(entries.map(|entry| entry.path()));
        } else {
            bytes += about.len();
        }
    }
    Ok(bytes)
}

/// What `tar.exe` is told, started in the folder `home`: write a ZIP
/// called `part` there, holding each input under its own name. `None`
/// when a folder it has to be pointed at would not reach it intact.
fn arguments(part: &OsStr, home: &Path, inputs: &[PathBuf]) -> Option<Vec<String>> {
    // Names in a ZIP are UTF-8 or a guess; make them UTF-8.
    let mut arguments: Vec<String> = ["--format", "zip", "--options", "hdrcharset=UTF-8", "-cf"]
        .map(str::to_owned)
        .into();
    arguments.push(part.to_str()?.to_owned());

    let mut folders: Vec<&Path> = vec![home];
    for input in inputs {
        let folder = input.parent()?;
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    for folder in folders {
        if folder != home {
            // Only the leaf names are checked by the survey. A folder
            // that tar is sent to by name has to fit as a whole.
            if !fits_legacy(folder.as_os_str()) {
                return None;
            }
            arguments.push("-C".to_owned());
            arguments.push(folder.to_str()?.to_owned());
        }
        for input in inputs.iter().filter(|input| input.parent() == Some(folder)) {
            arguments.push(entry_name(input.file_name()?.to_str()?));
        }
    }
    Some(arguments)
}

/// A name as tar takes it. One that starts like an option, or like a
/// reference to another archive, is marked as a plain file in the folder.
fn entry_name(name: &str) -> String {
    if name.starts_with(['-', '@']) {
        format!("./{name}")
    } else {
        name.to_owned()
    }
}
