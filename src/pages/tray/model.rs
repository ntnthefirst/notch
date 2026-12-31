//! What the tray page is lent, and what it asks for. The app keeps all
//! of it: the page has no more than a scroll position and the file it
//! shows large.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::convert::plan::Target;
use crate::platform::thumbnails::{Found, Purpose};
use crate::qr::Matrix;
use crate::shelf::model::{ItemId, Shelf};
use crate::shelf::select::Mods;
use crate::smart::document::Program;
use crate::strings::Text;

/// What the page is about right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The kept files.
    #[default]
    Shelf,
    Convert,
    Phone,
}

/// The pictures of files. Asking never waits: what is not there yet is
/// made, and the page is drawn again when it is ready.
pub trait Pictures {
    fn find(&self, path: &Path, purpose: Purpose, scale: f32) -> Found;
}

/// Everything the tray page shows.
#[derive(Clone, Copy)]
pub struct TrayModel<'a> {
    pub view: View,
    pub shelf: &'a Shelf,
    /// Something that went wrong with the files, until the user does the
    /// next thing.
    pub problem: Option<&'a str>,
    pub conversion: Conversion<'a>,
    pub sharing: Sharing<'a>,
    /// The conversion that ended while the user was not looking at it.
    pub finished: Option<Finished<'a>>,
    pub pictures: &'a dyn Pictures,
}

/// Files that are to be converted, and how far that is.
#[derive(Clone, Copy)]
pub struct Conversion<'a> {
    pub inputs: &'a [PathBuf],
    pub stage: Stage<'a>,
}

#[derive(Clone, Copy)]
pub enum Stage<'a> {
    /// Finding out what the files are and what this PC can make of them.
    Looking,
    /// The user has the choice.
    Choosing {
        /// The most likely one first.
        targets: &'a [Target],
        /// Why the last try failed, or what this PC lacks for more.
        note: Option<Note>,
    },
    /// Being made: into what, and how far, from 0 to 1.
    Running { target: Target, done: f32 },
    /// These files were made.
    Done { made: &'a [PathBuf] },
}

/// A sentence beside the choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    Failed(Text),
    /// The files can become more on a PC that has this.
    Lacking(Text),
}

/// A conversion that ended, for the small notch and the home page.
#[derive(Clone, Copy)]
pub struct Finished<'a> {
    /// When it did, on the clock of the app.
    pub at_ms: u64,
    /// The name of the first file: what was made, or when it failed what
    /// should have been converted.
    pub name: &'a str,
    /// How many files there are.
    pub files: usize,
    pub failed: bool,
}

/// How sharing with a phone stands.
#[derive(Clone, Copy)]
pub struct Sharing<'a> {
    pub stage: Link<'a>,
    /// The files the phone can download, by name, and whether it has.
    pub offered: &'a [Offered],
    /// The files the phone sent, the newest first.
    pub received: &'a [Received],
}

#[derive(Clone, Copy)]
pub enum Link<'a> {
    Starting,
    /// A phone can come in with this code.
    Open(&'a Matrix),
    /// It stopped by itself, after a while without a phone.
    Ended,
    Failed(Text),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Offered {
    pub name: String,
    pub fetched: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Received {
    pub path: PathBuf,
    pub bytes: u64,
}

/// What the page asks the app for, beside what every page can.
#[derive(Clone, PartialEq, Eq)]
pub enum TrayEffect {
    Show(View),
    /// A click on a file: select it as Explorer would.
    Pick(ItemId, Mods),
    PickAll,
    /// Take files off the list. The files themselves stay.
    Remove(Vec<ItemId>),
    /// Open a file or a folder with the program Windows has for it.
    Open(PathBuf),
    /// Turn the files that wait into this.
    Convert(Target),
    /// Make a PDF of the document that is open in this program.
    SaveOpenDocument(Program),
    /// Stop the conversion.
    Cancel,
    /// Put the files that were made on the list.
    KeepMade,
    /// Share again after it stopped or failed.
    ShareAgain,
}

/// Paths and names stay out: they can be private.
impl fmt::Debug for TrayEffect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Show(view) => write!(f, "Show({view:?})"),
            Self::Pick(id, mods) => write!(f, "Pick({id:?}, {mods:?})"),
            Self::PickAll => f.write_str("PickAll"),
            Self::Remove(ids) => write!(f, "Remove({})", ids.len()),
            Self::Open(_) => f.write_str("Open(..)"),
            Self::Convert(target) => write!(f, "Convert({target:?})"),
            Self::SaveOpenDocument(program) => write!(f, "SaveOpenDocument({program:?})"),
            Self::Cancel => f.write_str("Cancel"),
            Self::KeepMade => f.write_str("KeepMade"),
            Self::ShareAgain => f.write_str("ShareAgain"),
        }
    }
}

/// The same for what the page is lent.
impl fmt::Debug for TrayModel<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrayModel")
            .field("view", &self.view)
            .field("files", &self.shelf.items().len())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Finished<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (files, failed) = (self.files, self.failed);
        write!(f, "Finished({files} files, failed: {failed})")
    }
}

impl fmt::Debug for Offered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Offered(fetched: {})", self.fetched)
    }
}

impl fmt::Debug for Received {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Received({} bytes)", self.bytes)
    }
}

/// The name of the file at `path`, for showing.
pub fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_path_or_name_shows_up_in_debug_output() {
        let path = PathBuf::from(r"C:\Users\ada\geheim.pdf");
        let said = [
            format!("{:?}", TrayEffect::Open(path.clone())),
            format!(
                "{:?}",
                Offered {
                    name: name_of(&path),
                    fetched: true
                }
            ),
            format!("{:?}", Received { path, bytes: 7 }),
        ];
        assert_eq!(
            said,
            ["Open(..)", "Offered(fetched: true)", "Received(7 bytes)"]
        );
    }

    #[test]
    fn a_file_is_called_by_its_name_and_a_drive_by_itself() {
        assert_eq!(name_of(Path::new(r"C:\a\b.txt")), "b.txt");
        assert_eq!(name_of(Path::new(r"C:\")), r"C:\");
    }
}
