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
use std::sync::Arc;

use self::format::{HEADER_BYTES, Kind};
use self::job::Engine;
use self::office::{Program, Wanted};
use self::plan::{Abilities, Target};
use crate::children::Children;
use crate::platform::com::{Apartment, Threading};
use crate::platform::{office as installed_office, transcode};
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
/// to take its name from, and `children` runs the programs that some
/// targets need.
pub fn engine(
    target: Target,
    inputs: Vec<PathBuf>,
    lang: Lang,
    children: Arc<dyn Children>,
) -> Box<dyn Engine> {
    match target {
        Target::Picture(format) => Box::new(picture::Pictures::new(inputs, format)),
        Target::PicturesToPdf => Box::new(pdf::images::PicturesToPdf::new(inputs)),
        Target::PdfPages(format) => Box::new(pdf::render::PdfToImages::new(inputs, format)),
        Target::MergePdf => Box::new(pdf::merge::Merge::new(inputs, lang)),
        Target::SplitPdf => Box::new(pdf::split::Split::new(inputs)),
        Target::Video => Box::new(media::Media::video(inputs)),
        Target::Audio(format) | Target::Sound(format) => {
            Box::new(media::Media::sound(inputs, format))
        }
        Target::Zip => Box::new(zip::Zip::new(inputs, children)),
        Target::DocumentPdf => documents(inputs, Wanted::Pdf, children),
        Target::PdfToWord => documents(inputs, Wanted::Word, children),
    }
}

/// The user's own Office when it has a program for every one of these
/// files, and LibreOffice otherwise.
fn documents(inputs: Vec<PathBuf>, wanted: Wanted, children: Arc<dyn Children>) -> Box<dyn Engine> {
    if office::can_convert(&inputs, wanted) {
        Box::new(office::Documents::new(inputs, wanted))
    } else {
        Box::new(libre::Libre::new(inputs, wanted, children))
    }
}

/// What this PC can convert beyond what every Windows can, for
/// [`plan::targets`]. It asks Windows for its codecs and looks up
/// whether Office or LibreOffice is installed, without starting either.
///
/// This takes a moment and waits for Windows: call it away from the
/// thread that draws.
pub fn abilities() -> Abilities {
    // Windows is asked on a thread of its own, because the caller may
    // be in a kind of COM apartment in which waiting for it would hang.
    let asked = std::thread::Builder::new().spawn(|| {
        let _com = Apartment::enter(Threading::Multi).ok()?;
        Some(transcode::encoders())
    });
    let encoders = asked.ok().and_then(|asked| asked.join().ok()).flatten();
    let encoders = encoders.unwrap_or_default();
    let libre = libre::installed().is_some();
    let has = |program| libre || installed_office::installed(program);
    Abilities {
        mp4: encoders.h264 && encoders.aac,
        mp3: encoders.mp3,
        m4a: encoders.aac,
        wav: encoders.transcoder,
        flac: encoders.flac,
        text_pdf: has(Program::Word),
        sheet_pdf: has(Program::Excel),
        slides_pdf: has(Program::PowerPoint),
        pdf_word: has(Program::Word),
    }
}
