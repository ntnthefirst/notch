//! Pictures into one PDF, a page for each.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use super::book::{Book, page_size};
use super::copy::cannot_write;
use super::jpeg::{self, Frame};
use crate::convert::job::{Engine, Stop, Task};
use crate::convert::output::{PartFile, place};
use crate::convert::picture::unreadable;
use crate::platform::com::{Apartment, Threading};
use crate::platform::wic::{Failure, Imaging, Picture};
use crate::strings::Text;
use crate::theme::convert::JPEG_QUALITY;

/// Makes a PDF beside the first picture, with every picture on a page
/// of its own size, in the order given.
pub struct PicturesToPdf {
    inputs: Vec<PathBuf>,
}

impl PicturesToPdf {
    pub const fn new(inputs: Vec<PathBuf>) -> Self {
        Self { inputs }
    }
}

impl Engine for PicturesToPdf {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let first = self.inputs.first().ok_or(Text::ConvertNothing)?;
        let (folder, stem) = place(first).ok_or(Text::ConvertNothing)?;
        let _com = Apartment::enter(Threading::Multi).map_err(|_| Text::ConvertFailed)?;
        let imaging = Imaging::new().map_err(|_| Text::ConvertFailed)?;
        let part = PartFile::create(&folder, &stem, "pdf").map_err(cannot_write)?;
        // Declared after the part file, so the file is closed before a
        // failure removes it.
        let file = File::create(part.path()).map_err(cannot_write)?;
        let mut book = Book::new(BufWriter::new(file)).map_err(cannot_write)?;

        let count = self.inputs.len();
        for (index, input) in self.inputs.iter().enumerate() {
            task.check()?;
            let picture = imaging.open(input).map_err(|_| unreadable(input))?;
            let mut keep_going = |done| {
                task.progress_in(index, count, done);
                task.check().is_ok()
            };
            let (bytes, frame) = as_jpeg(&picture, input, &mut keep_going)?;
            let size = page_size(picture.size(), picture.dpi());
            let profile = picture.profile();
            book.page(&bytes, frame, size, profile.as_deref())
                .map_err(cannot_write)?;
            task.progress_in(index, count, 1.0);
        }
        book.finish().map_err(cannot_write)?;
        Ok(vec![part.keep().map_err(cannot_write)?])
    }
}

/// The picture as a JPEG. A file that is one already goes in byte for
/// byte, which is quicker and loses nothing.
fn as_jpeg(
    picture: &Picture,
    input: &Path,
    keep_going: &mut dyn FnMut(f32) -> bool,
) -> Result<(Vec<u8>, Frame), Stop> {
    let size = picture.size();
    let fits = |frame: &Frame| (frame.width, frame.height) == size;
    let as_it_is = picture
        .is_plain_jpeg()
        .then(|| fs::read(input).ok())
        .flatten();
    if let Some(bytes) = as_it_is {
        if let Some(frame) = jpeg::frame(&bytes).filter(fits) {
            return Ok((bytes, frame));
        }
    }
    let bytes = match picture.jpeg(JPEG_QUALITY, keep_going) {
        Ok(bytes) => bytes,
        Err(Failure::Stopped) => return Err(Stop::Cancelled),
        Err(Failure::Windows(_)) => return Err(Text::ConvertFailed.into()),
    };
    let frame = jpeg::frame(&bytes)
        .filter(fits)
        .ok_or(Text::ConvertFailed)?;
    Ok((bytes, frame))
}
