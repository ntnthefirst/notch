//! What a set of files can be turned into, most likely first, and what
//! the result is called.

use super::format::{AudioFormat, Document, ImageFormat, Kind, PageFormat};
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
    /// Every PDF becomes a Word document.
    PdfToWord,
    /// Every video becomes an MP4 that plays anywhere.
    Video,
    /// Every sound file becomes one in this format.
    Audio(AudioFormat),
    /// The sound of every video becomes a file in this format.
    Sound(AudioFormat),
    /// Every office document becomes a PDF.
    DocumentPdf,
    /// Everything goes into one ZIP.
    Zip,
}

/// What this PC can make beyond what every Windows can: that depends on
/// the codecs and the office programs that are installed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    /// Video can be written as MP4.
    pub mp4: bool,
    /// The sound formats that can be written.
    pub mp3: bool,
    pub m4a: bool,
    pub wav: bool,
    pub flac: bool,
    /// The kinds of office document that can become a PDF.
    pub text_pdf: bool,
    pub sheet_pdf: bool,
    pub slides_pdf: bool,
    /// A PDF can become a Word document.
    pub pdf_word: bool,
}

impl Abilities {
    pub const fn writes(&self, format: AudioFormat) -> bool {
        match format {
            AudioFormat::Mp3 => self.mp3,
            AudioFormat::M4a => self.m4a,
            AudioFormat::Wav => self.wav,
            AudioFormat::Flac => self.flac,
        }
    }

    pub const fn prints(&self, document: Document) -> bool {
        match document {
            Document::Text => self.text_pdf,
            Document::Sheet => self.sheet_pdf,
            Document::Slides => self.slides_pdf,
        }
    }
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
            Self::PdfToWord => "pdf-docx",
            Self::Video => "mp4",
            Self::Audio(format) => format.extension(),
            Self::Sound(AudioFormat::Mp3) => "sound-mp3",
            Self::Sound(AudioFormat::M4a) => "sound-m4a",
            Self::Sound(AudioFormat::Wav) => "sound-wav",
            Self::Sound(AudioFormat::Flac) => "sound-flac",
            Self::DocumentPdf => "doc-pdf",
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
            Self::PdfToWord => Text::ConvertToWord,
            Self::Video => Text::ConvertToMp4,
            Self::Audio(AudioFormat::Mp3) => Text::ConvertToMp3,
            Self::Audio(AudioFormat::M4a) => Text::ConvertToM4a,
            Self::Audio(AudioFormat::Wav) => Text::ConvertToWav,
            Self::Audio(AudioFormat::Flac) => Text::ConvertToFlac,
            Self::Sound(AudioFormat::Mp3) => Text::ConvertSoundToMp3,
            Self::Sound(AudioFormat::M4a) => Text::ConvertSoundToM4a,
            Self::Sound(AudioFormat::Wav) => Text::ConvertSoundToWav,
            Self::Sound(AudioFormat::Flac) => Text::ConvertSoundToFlac,
            Self::DocumentPdf => Text::ConvertToPdf,
            Self::Zip => Text::ConvertToZip,
        }
    }
}

/// Everything these files can be turned into on this PC, most likely
/// first.
///
/// `used` is how often each target was chosen before, in the shape the
/// usage counters give it. What was chosen more often comes first; what
/// was never chosen keeps its place.
pub fn targets(inputs: &[Kind], used: &[Used], can: &Abilities) -> Vec<Target> {
    let mut targets = likely(inputs, can);
    let uses = |target: &Target| {
        let known = used.iter().find(|entry| entry.name == target.key());
        Reverse(known.map_or(0, |entry| entry.uses))
    };
    targets.sort_by_key(uses);
    targets
}

/// The one sentence for files that could become something if only the
/// PC had the program for it: office documents on a PC without Office
/// and without LibreOffice.
pub fn missing(inputs: &[Kind], can: &Abilities) -> Option<Text> {
    let documents = !inputs.is_empty() && inputs.iter().all(|kind| is_document(*kind));
    (documents && !likely(inputs, can).contains(&Target::DocumentPdf))
        .then_some(Text::ConvertPdfNeedsOffice)
}

fn is_document(kind: Kind) -> bool {
    matches!(kind, Kind::Document(_))
}

fn likely(inputs: &[Kind], can: &Abilities) -> Vec<Target> {
    if inputs.is_empty() {
        return Vec::new();
    }
    let many = inputs.len() > 1;
    let all = |test: fn(Kind) -> bool| inputs.iter().all(|kind| test(*kind));
    let mut targets = if all(|kind| matches!(kind, Kind::Picture(_))) {
        for_pictures(inputs, many)
    } else if all(|kind| kind == Kind::Pdf) {
        for_pdfs(many, can)
    } else if all(|kind| matches!(kind, Kind::Audio(_))) {
        for_sound(inputs, can)
    } else if all(|kind| kind == Kind::Video) {
        for_video(can)
    } else if all(is_document) {
        for_documents(inputs, can)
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

fn for_pdfs(many: bool, can: &Abilities) -> Vec<Target> {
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
    if can.pdf_word {
        targets.push(Target::PdfToWord);
    }
    targets
}

/// The sound formats this PC can write, most wanted first.
fn sound_formats(can: &Abilities) -> impl Iterator<Item = AudioFormat> + '_ {
    const ORDER: [AudioFormat; 4] = [
        AudioFormat::Mp3,
        AudioFormat::M4a,
        AudioFormat::Wav,
        AudioFormat::Flac,
    ];
    ORDER.into_iter().filter(|format| can.writes(*format))
}

fn for_sound(inputs: &[Kind], can: &Abilities) -> Vec<Target> {
    // A format every file already has would change nothing.
    let changes_something = |format: &AudioFormat| {
        inputs
            .iter()
            .any(|kind| *kind != Kind::Audio(Some(*format)))
    };
    sound_formats(can)
        .filter(changes_something)
        .map(Target::Audio)
        .collect()
}

fn for_video(can: &Abilities) -> Vec<Target> {
    let mut targets = Vec::new();
    if can.mp4 {
        targets.push(Target::Video);
    }
    targets.extend(sound_formats(can).map(Target::Sound));
    targets
}

fn for_documents(inputs: &[Kind], can: &Abilities) -> Vec<Target> {
    let printable = |kind: &Kind| matches!(kind, Kind::Document(document) if can.prints(*document));
    if inputs.iter().all(printable) {
        vec![Target::DocumentPdf]
    } else {
        Vec::new()
    }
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
