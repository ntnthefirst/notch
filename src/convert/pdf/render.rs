//! The pages of a PDF as pictures, drawn by the reader of Windows.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use super::copy::cannot_write;
use crate::convert::format::PageFormat;
use crate::convert::job::{Engine, Stop, Task};
use crate::convert::output::{PartFile, PartFolder, place};
use crate::convert::plan::part_name;
use crate::platform::com::{Apartment, Threading};
use crate::platform::pdf::{Drawing, Failure, Pdf};
use crate::strings::Text;
use crate::theme::convert::{PDF_RENDER_DPI, PDF_RENDER_MAX_SIDE, PDF_UNITS_PER_INCH};

/// Draws every page of every PDF as a picture. A PDF of one page gives
/// one picture beside it; one of more pages gives a folder of them.
pub struct PdfToImages {
    inputs: Vec<PathBuf>,
    format: PageFormat,
}

impl PdfToImages {
    pub const fn new(inputs: Vec<PathBuf>, format: PageFormat) -> Self {
        Self { inputs, format }
    }
}

/// What one PDF became, still under its unfinished name.
enum Part {
    File(PartFile),
    Folder(PartFolder),
}

impl Engine for PdfToImages {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        if self.inputs.is_empty() {
            return Err(Text::ConvertNothing.into());
        }
        let _com = Apartment::enter(Threading::Multi).map_err(|_| Text::ConvertFailed)?;
        // Nothing gets its real name before every PDF is drawn.
        let mut parts = Vec::new();
        for (index, input) in self.inputs.iter().enumerate() {
            task.check()?;
            let pdf = Pdf::open(input).map_err(|failure| not_opened(input, &failure))?;
            let progress = |share: f32| task.progress_in(index, self.inputs.len(), share);
            parts.push(self.draw_all(task, &pdf, input, &progress)?);
        }
        let keep = |part: Part| match part {
            Part::File(file) => file.keep(),
            Part::Folder(folder) => folder.keep(),
        };
        let kept: Result<Vec<PathBuf>, _> = parts.into_iter().map(keep).collect();
        Ok(kept.map_err(cannot_write)?)
    }
}

impl PdfToImages {
    fn draw_all(
        &self,
        task: &Task,
        pdf: &Pdf,
        input: &Path,
        progress: &dyn Fn(f32),
    ) -> Result<Part, Stop> {
        let (folder, stem) = place(input).ok_or(Text::ConvertNothing)?;
        let extension = self.format.extension();
        let count = pdf.page_count().map_err(|_| Text::ConvertPdfNoView)?;
        if count == 0 {
            return Err(Text::ConvertPdfNoView.into());
        }
        if count == 1 {
            let part = PartFile::create(&folder, &stem, extension).map_err(cannot_write)?;
            self.draw(pdf, 0, part.path())?;
            progress(1.0);
            return Ok(Part::File(part));
        }
        let mut parts = PartFolder::create(&folder, &stem).map_err(cannot_write)?;
        for page in 0..count {
            task.check()?;
            let name = part_name(&stem, page as usize + 1, count as usize, extension);
            self.draw(pdf, page, &parts.file(&name))?;
            progress((page + 1) as f32 / count as f32);
        }
        Ok(Part::Folder(parts))
    }

    fn draw(&self, pdf: &Pdf, page: u32, path: &Path) -> Result<(), Text> {
        let drawing = match self.format {
            PageFormat::Jpeg => Drawing::Jpeg,
            PageFormat::Png => Drawing::Png,
        };
        let size = pdf.page_size(page).map_err(|_| Text::ConvertFailed)?;
        let bytes = pdf.draw(page, pixels(size), drawing);
        fs::write(path, bytes.map_err(|_| Text::ConvertFailed)?).map_err(cannot_write)
    }
}

/// Why a PDF did not open, as a sentence.
fn not_opened(input: &Path, failure: &Failure) -> Text {
    match failure {
        Failure::Locked => Text::ConvertPdfLocked,
        Failure::Windows(_) if File::open(input).is_err() => Text::ConvertCannotRead,
        Failure::Windows(_) => Text::ConvertPdfNoView,
    }
}

/// How many pixels a page is drawn at, from its size in units of 1/96
/// inch: sharp enough to read and print, within what stays workable.
pub fn pixels(size: (f64, f64)) -> (u32, u32) {
    let scale = PDF_RENDER_DPI / PDF_UNITS_PER_INCH;
    let longest = size.0.max(size.1) * scale;
    let scale = scale * (PDF_RENDER_MAX_SIDE / longest).min(1.0);
    // A size that is no number gives the smallest picture there is.
    let side = |units: f64| ((units * scale).round() as u32).clamp(1, PDF_RENDER_MAX_SIDE as u32);
    (side(size.0), side(size.1))
}
