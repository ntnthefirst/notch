//! Pictures to pictures in another format, through the codecs of Windows.

use std::fs::File;
use std::path::{Path, PathBuf};

use super::format::{ImageFormat, Kind};
use super::job::{Engine, Stop, Task};
use super::output::{PartFile, place};
use crate::platform::com::{Apartment, Threading};
use crate::platform::wic::{Container, Encoding, Failure, Imaging};
use crate::strings::Text;
use crate::theme::convert::JPEG_QUALITY;

#[cfg(test)]
mod tests;

/// Turns every picture into a new one in the given format, beside the
/// original. A picture that already has the format is left out, unless
/// it is to be made smaller.
pub struct Pictures {
    inputs: Vec<PathBuf>,
    format: ImageFormat,
    quality: u8,
    bounds: Option<(u32, u32)>,
}

impl Pictures {
    pub fn new(inputs: Vec<PathBuf>, format: ImageFormat) -> Self {
        Self {
            inputs,
            format,
            quality: JPEG_QUALITY,
            bounds: None,
        }
    }

    /// The JPEG quality in percent. Other formats have none.
    pub fn quality(mut self, percent: u8) -> Self {
        self.quality = percent;
        self
    }

    /// Makes pictures that are larger than this fit inside it, keeping
    /// their proportions. Smaller ones keep their size.
    pub fn fit_within(mut self, width: u32, height: u32) -> Self {
        self.bounds = Some((width, height));
        self
    }

    /// Whether converting this file would change nothing.
    fn is_done_already(&self, input: &Path) -> bool {
        self.bounds.is_none() && super::kind_of(input) == Kind::Picture(Some(self.format))
    }
}

impl Engine for Pictures {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let inputs: Vec<&PathBuf> = self
            .inputs
            .iter()
            .filter(|input| !self.is_done_already(input))
            .collect();
        if inputs.is_empty() {
            return Err(Text::ConvertNothing.into());
        }
        let _com = Apartment::enter(Threading::Multi).map_err(|_| Text::ConvertFailed)?;
        let imaging = Imaging::new().map_err(|_| Text::ConvertFailed)?;
        let encoding = Encoding {
            container: container(self.format),
            quality: self.quality,
        };

        // Nothing gets its real name before every picture is written, so
        // a failure halfway leaves no loose results behind.
        let mut parts = Vec::new();
        for (index, input) in inputs.iter().enumerate() {
            task.check()?;
            let (folder, stem) = place(input).ok_or(Text::ConvertNothing)?;
            let mut picture = imaging.open(input).map_err(|_| unreadable(input))?;
            if let Some(bounds) = self.bounds {
                picture.fit_within(bounds);
            }
            let part = PartFile::create(&folder, &stem, self.format.extension())
                .map_err(|_| Text::ConvertCannotWrite)?;
            let mut keep_going = |done| {
                task.progress_in(index, inputs.len(), done);
                task.check().is_ok()
            };
            match picture.save(part.path(), encoding, &mut keep_going) {
                Ok(()) => parts.push(part),
                Err(Failure::Stopped) => return Err(Stop::Cancelled),
                Err(Failure::Windows(_)) => return Err(Text::ConvertFailed.into()),
            }
        }
        let keep = |part: PartFile| part.keep().map_err(|_| Text::ConvertCannotWrite.into());
        parts.into_iter().map(keep).collect()
    }
}

pub(super) fn container(format: ImageFormat) -> Container {
    match format {
        ImageFormat::Jpeg => Container::Jpeg,
        ImageFormat::Png => Container::Png,
        ImageFormat::Bmp => Container::Bmp,
        ImageFormat::Tiff => Container::Tiff,
        ImageFormat::Gif => Container::Gif,
    }
}

/// Why a picture did not open: the file itself, or no codec for it.
pub(super) fn unreadable(input: &Path) -> Text {
    if File::open(input).is_ok() {
        Text::ConvertPictureUnknown
    } else {
        Text::ConvertCannotRead
    }
}
