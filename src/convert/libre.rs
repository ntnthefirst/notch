//! Office documents through LibreOffice, for a PC without Office.
//!
//! LibreOffice runs as a hidden helper without any window, with a
//! profile folder of its own: that keeps it away from the user's
//! settings, and keeps it from handing the work to a LibreOffice the
//! user has open. It opens a copy, because it leaves a mark beside what
//! it opens. It names its result itself, so it writes into a folder of
//! ours and the result is moved to its place afterwards.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::job::{Engine, Stop, Task};
use super::office::{Wanted, program_for};
use super::output::{PartFile, place};
use super::sealed::is_sealed;
use super::workspace::Workspace;
use crate::children::{self, Children, Command};
use crate::platform::registry_value;
use crate::strings::Text;
use crate::theme::convert::LIBRE_TIMEOUT;

#[cfg(test)]
mod tests;

/// The program of LibreOffice that takes commands.
const PROGRAM: &str = "soffice.exe";
/// Where an installed LibreOffice says in which folder its programs
/// are, for 64 and for 32 bits.
const INSTALL_KEYS: [&str; 2] = [
    r"SOFTWARE\LibreOffice\UNO\InstallPath",
    r"SOFTWARE\WOW6432Node\LibreOffice\UNO\InstallPath",
];

/// Where LibreOffice is installed, if it is. This reads the registry
/// and looks at the disk; nothing is started.
pub fn installed() -> Option<PathBuf> {
    let user = registry_value::read_text(INSTALL_KEYS[0], "")
        .ok()
        .flatten();
    let machine = INSTALL_KEYS
        .iter()
        .filter_map(|key| registry_value::read_machine_text(key, ""));
    let registered = user.into_iter().chain(machine).collect();
    let roots = ["ProgramFiles", "ProgramFiles(x86)"];
    let roots = roots.iter().filter_map(env::var_os).map(PathBuf::from);
    candidates(registered, roots.collect())
        .into_iter()
        .find(|program| program.is_file())
}

/// Where to look for the program: where the registry says first, then
/// where the installer puts it by default.
fn candidates(registered: Vec<String>, program_roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let registered = registered.into_iter().map(PathBuf::from);
    let standard = program_roots
        .into_iter()
        .map(|root| root.join("LibreOffice").join("program"));
    registered
        .chain(standard)
        .map(|folder| folder.join(PROGRAM))
        .collect()
}

/// What LibreOffice is told to convert one file: no window, no
/// questions, its own `profile`, and the result into `results`. `None`
/// when the profile folder cannot be written as an address.
pub fn command(
    program: &Path,
    source: &Path,
    results: &Path,
    profile: &Path,
    wanted: Wanted,
) -> Option<Command> {
    let quiet = [
        "--headless",
        "--invisible",
        "--norestore",
        "--nologo",
        "--nodefault",
        "--nofirststartwizard",
        "--nolockcheck",
    ];
    let mut arguments: Vec<OsString> = quiet.iter().map(OsString::from).collect();
    arguments.push(format!("-env:UserInstallation={}", file_url(profile)?).into());
    match wanted {
        Wanted::Pdf => arguments.extend(["--convert-to".into(), "pdf".into()]),
        // A PDF is opened as running text, not as a drawing, and written
        // in the format of Word since 2007.
        Wanted::Word => arguments.extend([
            "--infilter=writer_pdf_import".into(),
            "--convert-to".into(),
            "docx:MS Word 2007 XML".into(),
        ]),
    }
    arguments.extend(["--outdir".into(), results.into(), source.into()]);
    let command = Command::new(program);
    Some(arguments.into_iter().fold(command, Command::arg))
}

/// A folder on a drive as a `file:` address, the way LibreOffice wants
/// its profile folder named. `None` for a path that is not on a drive
/// or is no text.
fn file_url(folder: &Path) -> Option<String> {
    let path = folder.to_str()?;
    let mut letters = path.chars();
    let on_a_drive = letters
        .next()
        .is_some_and(|drive| drive.is_ascii_alphabetic())
        && letters.next() == Some(':')
        && letters.next() == Some('\\');
    if !on_a_drive {
        return None;
    }
    let mut url = String::from("file:///");
    for byte in path.bytes() {
        match byte {
            b'\\' => url.push('/'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b':' => {
                url.push(char::from(byte));
            }
            other => url.push_str(&format!("%{other:02X}")),
        }
    }
    Some(url)
}

/// Turns every file into a new one beside the original.
pub struct Libre {
    inputs: Vec<PathBuf>,
    wanted: Wanted,
    program: Option<PathBuf>,
    children: Arc<dyn Children>,
    /// Where LibreOffice keeps its profile and writes its results.
    room: PathBuf,
}

impl Libre {
    pub fn new(inputs: Vec<PathBuf>, wanted: Wanted, children: Arc<dyn Children>) -> Self {
        Self {
            inputs,
            wanted,
            program: installed(),
            children,
            room: Workspace::root(),
        }
    }

    /// The files that can be converted, as full paths.
    fn sources(&self) -> Result<Vec<PathBuf>, Stop> {
        let mut sources = Vec::new();
        for input in &self.inputs {
            if program_for(super::kind_of(input), self.wanted).is_none() {
                continue;
            }
            let source = std::path::absolute(input).map_err(|_| Text::ConvertCannotRead)?;
            let mut file = File::open(&source).map_err(|_| Text::ConvertCannotRead)?;
            if is_sealed(&mut file) {
                return Err(Text::ConvertProtected.into());
            }
            sources.push(source);
        }
        if sources.is_empty() {
            return Err(Text::ConvertNothing.into());
        }
        Ok(sources)
    }

    fn convert(
        &self,
        program: &Path,
        source: &Path,
        index: usize,
        room: &Workspace,
        task: &Task,
    ) -> Result<PartFile, Stop> {
        let extension = self.wanted.extension();
        let results = room.path().join(index.to_string());
        fs::create_dir(&results).map_err(|_| Text::ConvertCannotWrite)?;
        let (folder, stem) = place(source).ok_or(Text::ConvertNothing)?;
        let part =
            PartFile::create(&folder, &stem, extension).map_err(|_| Text::ConvertCannotWrite)?;
        let copy = room.copy_of(index, source)?;
        // The same for every file: setting it up takes the most time.
        let profile = room.path().join("profile");
        let command =
            command(program, &copy, &results, &profile, self.wanted).ok_or(Text::ConvertFailed)?;
        let output = self
            .children
            .run(&command, LIBRE_TIMEOUT, task.cancel_flag(), &mut || {})
            .map_err(|failure| {
                children::sentence(&failure).map_or(Stop::Cancelled, Stop::Failed)
            })?;
        // The result is the one file in its folder. A failure leaves
        // none, whatever the exit code says.
        let made = only_file(&results, extension).filter(|_| output.code == 0);
        part.fill_from(&made.ok_or(Text::ConvertFailed)?)?;
        Ok(part)
    }
}

impl Engine for Libre {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let program = self.program.as_deref().filter(|program| program.is_file());
        // A file that cannot be read is the first thing to say: no program
        // would help there.
        let sources = self.sources()?;
        let program = program.ok_or(Text::ConvertNoOffice)?;
        let room = Workspace::create(&self.room).map_err(|_| Text::ConvertCannotWrite)?;

        // Nothing gets its real name before every file is written.
        let mut parts = Vec::new();
        for (index, source) in sources.iter().enumerate() {
            task.check()?;
            task.progress_in(index, sources.len(), 0.0);
            parts.push(self.convert(program, source, index, &room, task)?);
        }
        task.check()?;
        let keep = |part: PartFile| part.keep().map_err(|_| Text::ConvertCannotWrite.into());
        let kept = parts.into_iter().map(keep).collect();
        task.progress(1.0);
        kept
    }
}

/// The single file with this extension in a folder.
fn only_file(folder: &Path, extension: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?;
    let mut files = entries.flatten().map(|entry| entry.path()).filter(|path| {
        let fits = path
            .extension()
            .is_some_and(|found| found.eq_ignore_ascii_case(extension));
        fits && path.is_file()
    });
    let only = files.next()?;
    files.next().is_none().then_some(only)
}
