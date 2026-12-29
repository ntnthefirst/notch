//! What a set of files can be turned into, most likely first, and what
//! the result is called.

use super::format::{ImageFormat, Kind, PageFormat};
use crate::smart::counters::Used;
use crate::strings::Text;
use crate::theme::convert::NAME_ATTEMPTS;
use std::cmp::Reverse;

#[cfg(test)]
mod tests;

/// One thing a set of files can be turned into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Every picture becomes a picture in this format.
    Picture(ImageFormat),
    /// All pictures become the pages of one PDF.
    PicturesToPdf,
    /// Every page of a PDF becomes a picture in this format.
    PdfPages(PageFormat),
    /// All PDFs become one PDF.
    MergePdf,
    /// Every page of a PDF becomes a PDF of its own.
    SplitPdf,
    /// Everything goes into one ZIP.
    Zip,
}

impl Target {
    /// The name under which uses of this target are counted, as
    /// [`crate::smart::counters::Usage::Format`]. Never change one.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Picture(format) => format.extension(),
            Self::PicturesToPdf => "pdf",
            Self::PdfPages(PageFormat::Jpeg) => "pdf-jpg",
            Self::PdfPages(PageFormat::Png) => "pdf-png",
            Self::MergePdf => "merge-pdf",
            Self::SplitPdf => "split-pdf",
            Self::Zip => "zip",
        }
    }

    /// What the choice is called on screen.
    pub const fn label(self) -> Text {
        match self {
            Self::Picture(ImageFormat::Jpeg) => Text::ConvertToJpeg,
            Self::Picture(ImageFormat::Png) => Text::ConvertToPng,
            Self::Picture(ImageFormat::Bmp) => Text::ConvertToBmp,
            Self::Picture(ImageFormat::Tiff) => Text::ConvertToTiff,
            Self::Picture(ImageFormat::Gif) => Text::ConvertToGif,
            Self::PicturesToPdf => Text::ConvertToPdf,
            Self::PdfPages(PageFormat::Jpeg) => Text::ConvertPagesToJpeg,
            Self::PdfPages(PageFormat::Png) => Text::ConvertPagesToPng,
            Self::MergePdf => Text::ConvertMerge,
            Self::SplitPdf => Text::ConvertSplit,
            Self::Zip => Text::ConvertToZip,
        }
    }
}

/// Everything these files can be turned into, most likely first.
///
/// `used` is how often each target was chosen before, in the shape the
/// usage counters give it. What was chosen more often comes first; what
/// was never chosen keeps its place.
pub fn targets(inputs: &[Kind], used: &[Used]) -> Vec<Target> {
    let mut targets = likely(inputs);
    let uses = |target: &Target| {
        let known = used.iter().find(|entry| entry.name == target.key());
        Reverse(known.map_or(0, |entry| entry.uses))
    };
    targets.sort_by_key(uses);
    targets
}

fn likely(inputs: &[Kind]) -> Vec<Target> {
    if inputs.is_empty() {
        return Vec::new();
    }
    let many = inputs.len() > 1;
    let mut targets = if inputs.iter().all(|kind| matches!(kind, Kind::Picture(_))) {
        for_pictures(inputs, many)
    } else if inputs.iter().all(|kind| *kind == Kind::Pdf) {
        for_pdfs(many)
    } else {
        Vec::new()
    };
    targets.push(Target::Zip);
    targets
}

fn for_pictures(inputs: &[Kind], many: bool) -> Vec<Target> {
    const ORDER: [Target; 6] = [
        Target::Picture(ImageFormat::Jpeg),
        Target::Picture(ImageFormat::Png),
        Target::PicturesToPdf,
        Target::Picture(ImageFormat::Tiff),
        Target::Picture(ImageFormat::Bmp),
        Target::Picture(ImageFormat::Gif),
    ];
    // A format every picture already has would change nothing.
    let changes_something = |target: &Target| match target {
        Target::Picture(format) => inputs
            .iter()
            .any(|kind| *kind != Kind::Picture(Some(*format))),
        _ => true,
    };
    let mut targets: Vec<Target> = ORDER.into_iter().filter(changes_something).collect();
    if many {
        // Several pictures at once are most often the pages of one thing.
        targets.sort_by_key(|target| *target != Target::PicturesToPdf);
    }
    targets
}

fn for_pdfs(many: bool) -> Vec<Target> {
    let pages = [
        Target::PdfPages(PageFormat::Jpeg),
        Target::PdfPages(PageFormat::Png),
    ];
    let mut targets = Vec::new();
    if many {
        targets.push(Target::MergePdf);
    }
    targets.extend(pages);
    if !many {
        targets.push(Target::SplitPdf);
    }
    targets
}

/// The name to try on the given attempt, counted from one: `report.pdf`,
/// then `report (2).pdf`, `report (3).pdf` and so on. Without an extension
/// it is the name of a folder.
pub fn numbered(stem: &str, extension: &str, attempt: u32) -> String {
    let mut name = stem.to_owned();
    if attempt > 1 {
        name.push_str(&format!(" ({attempt})"));
    }
    if !extension.is_empty() {
        name.push('.');
        name.push_str(extension);
    }
    name
}

/// The first of those names that is not taken, so a conversion never
/// lands on a file that is already there. `None` when every one is taken.
pub fn free_name(stem: &str, extension: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    (1..=NAME_ATTEMPTS)
        .map(|attempt| numbered(stem, extension, attempt))
        .find(|name| !taken(name))
}

/// The name of one of `count` numbered parts, such as the pages of a PDF:
/// `report-07.png`. The number is as wide as the highest one, so the
/// parts sort in order.
pub fn part_name(stem: &str, number: usize, count: usize, extension: &str) -> String {
    let width = count.max(1).to_string().len();
    format!("{stem}-{number:0width$}.{extension}")
}
