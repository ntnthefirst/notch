//! Conversions: turning files into other files.
//!
//! [`plan`] says what a set of files can become. A [`job::Job`] then runs
//! one [`job::Engine`] on a thread of its own, with progress and cancel.
//!
//! One rule stands above all others here: a file of the user is never
//! overwritten or deleted. Every result is a new file beside the
//! original, written through [`output`] under a `.part` name and given
//! its real name only once it is complete.

pub mod format;
pub mod job;
pub mod libre;
pub mod media;
pub mod office;
pub mod output;
pub mod pdf;
pub mod picture;
pub mod plan;
mod sealed;
#[cfg(test)]
mod tests;
mod workspace;
pub mod zip;

use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use self::format::{HEADER_BYTES, Kind};
use self::job::Engine;
use self::plan::Target;
use crate::strings::Lang;

/// What the file at this path is to the converter, from its extension
/// and its first bytes. A folder is [`Kind::Other`].
pub fn kind_of(path: &Path) -> Kind {
    if path.is_dir() {
        return Kind::Other;
    }
    let mut header = Vec::with_capacity(HEADER_BYTES);
    // A file that cannot be read is judged by its extension alone.
    let _ =
        File::open(path).and_then(|file| file.take(HEADER_BYTES as u64).read_to_end(&mut header));
    let extension = path.extension().and_then(OsStr::to_str);
    Kind::of(extension, &header)
}

/// The engine that turns these files into the target, ready for a
/// [`job::Job`]. The language is for the one result that has no original
/// to take its name from.
pub fn engine(target: Target, inputs: Vec<PathBuf>, lang: Lang) -> Box<dyn Engine> {
    match target {
        Target::Picture(format) => Box::new(picture::Pictures::new(inputs, format)),
        Target::PicturesToPdf => Box::new(pdf::images::PicturesToPdf::new(inputs)),
        Target::PdfPages(format) => Box::new(pdf::render::PdfToImages::new(inputs, format)),
        Target::MergePdf => Box::new(pdf::merge::Merge::new(inputs, lang)),
        Target::SplitPdf => Box::new(pdf::split::Split::new(inputs)),
        Target::Zip => Box::new(zip::Zip::new(inputs)),
    }
}
