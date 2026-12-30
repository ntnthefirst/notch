//! Sound and video into other formats, through the codecs of Windows.

use std::fs::File;
use std::path::{Path, PathBuf};

use super::format::{AudioFormat, Kind};
use super::job::{Engine, Stop, Task};
use super::output::{PartFile, place};
use crate::platform::com::{Apartment, Threading};
use crate::platform::transcode::{self, Facts, Failure, Frame, Picture, Shape, Sound};
use crate::strings::Text;
use crate::theme::convert::{
    SOUND_BITS_BEST, SOUND_BITS_NORMAL, SOUND_BITS_SMALL, VIDEO_BITRATE_MAX, VIDEO_BITRATE_MIN,
    VIDEO_BITS_BEST, VIDEO_BITS_NORMAL, VIDEO_BITS_SMALL, VIDEO_RATE_DEFAULT, VIDEO_RATE_MAX,
    VIDEO_SIDE_MIN, VIDEO_SIDES_BEST, VIDEO_SIDES_NORMAL, VIDEO_SIDES_SMALL,
};

#[cfg(test)]
mod tests;

/// How good the result is, against how large.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    Small,
    #[default]
    Normal,
    Best,
}

impl Quality {
    /// The longest and the shortest side a video may keep.
    const fn sides(self) -> (u32, u32) {
        match self {
            Self::Small => VIDEO_SIDES_SMALL,
            Self::Normal => VIDEO_SIDES_NORMAL,
            Self::Best => VIDEO_SIDES_BEST,
        }
    }

    const fn bits_per_pixel(self) -> f64 {
        match self {
            Self::Small => VIDEO_BITS_SMALL,
            Self::Normal => VIDEO_BITS_NORMAL,
            Self::Best => VIDEO_BITS_BEST,
        }
    }

    /// Bits per second for sound that is packed.
    const fn sound_bits(self) -> u32 {
        match self {
            Self::Small => SOUND_BITS_SMALL,
            Self::Normal => SOUND_BITS_NORMAL,
            Self::Best => SOUND_BITS_BEST,
        }
    }
}

/// What every file is turned into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    Mp4,
    Sound(AudioFormat),
}

/// Turns every file into a new one beside the original: video into an
/// MP4 that plays anywhere, or sound, also that of a video, into a sound
/// file.
pub struct Media {
    inputs: Vec<PathBuf>,
    wanted: Wanted,
    quality: Quality,
}

impl Media {
    /// Every video becomes an MP4 with H.264 picture and AAC sound.
    pub fn video(inputs: Vec<PathBuf>) -> Self {
        Self::new(inputs, Wanted::Mp4)
    }

    /// Every file becomes sound in this format. Of a video only the
    /// sound is kept; sound that already has the format is left out.
    pub fn sound(inputs: Vec<PathBuf>, format: AudioFormat) -> Self {
        Self::new(inputs, Wanted::Sound(format))
    }

    fn new(inputs: Vec<PathBuf>, wanted: Wanted) -> Self {
        Self {
            inputs,
            wanted,
            quality: Quality::default(),
        }
    }

    pub fn quality(mut self, quality: Quality) -> Self {
        self.quality = quality;
        self
    }

    /// Whether converting this file would change nothing.
    fn is_done_already(&self, input: &Path) -> bool {
        match self.wanted {
            Wanted::Sound(format) => super::kind_of(input) == Kind::Audio(Some(format)),
            // An MP4 may hold video that not every player knows.
            Wanted::Mp4 => false,
        }
    }

    fn extension(&self) -> &'static str {
        match self.wanted {
            Wanted::Mp4 => "mp4",
            Wanted::Sound(format) => format.extension(),
        }
    }

    /// What to ask of Windows for a file that holds this.
    fn shape(&self, facts: &Facts) -> Result<Shape, Text> {
        let bits = self.quality.sound_bits();
        match self.wanted {
            Wanted::Mp4 => {
                let frame = facts.video.ok_or(Text::ConvertMediaFailed)?;
                Ok(Shape::Mp4(picture(frame, self.quality), bits))
            }
            Wanted::Sound(_) if !facts.sound => Err(Text::ConvertNoSound),
            Wanted::Sound(format) => Ok(Shape::Sound(match format {
                AudioFormat::Mp3 => Sound::Mp3(bits),
                AudioFormat::M4a => Sound::M4a(bits),
                AudioFormat::Wav => Sound::Wav,
                AudioFormat::Flac => Sound::Flac,
            })),
        }
    }
}

impl Engine for Media {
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

        // Nothing gets its real name before every file is written, so a
        // failure halfway leaves no loose results behind.
        let mut parts = Vec::new();
        for (index, input) in inputs.iter().enumerate() {
            task.check()?;
            let (folder, stem) = place(input).ok_or(Text::ConvertNothing)?;
            let facts = transcode::facts(input).map_err(|failure| reason(failure, input))?;
            let shape = self.shape(&facts)?;
            let part = PartFile::create(&folder, &stem, self.extension())
                .map_err(|_| Text::ConvertCannotWrite)?;
            let mut keep_going = |done| {
                task.progress_in(index, inputs.len(), done);
                task.check().is_ok()
            };
            transcode::transcode(input, part.path(), shape, &mut keep_going)
                .map_err(|failure| reason(failure, input))?;
            task.progress_in(index, inputs.len(), 1.0);
            parts.push(part);
        }
        let keep = |part: PartFile| part.keep().map_err(|_| Text::ConvertCannotWrite.into());
        parts.into_iter().map(keep).collect()
    }
}

/// Why a file was not converted, as the job reports it.
fn reason(failure: Failure, input: &Path) -> Stop {
    match failure {
        Failure::Stopped => Stop::Cancelled,
        Failure::NoCodec => Text::ConvertNoCodec.into(),
        Failure::DiskFull => Text::ConvertDiskFull.into(),
        // The file itself, or something in it that Windows trips over.
        Failure::Windows(_) if File::open(input).is_err() => Text::ConvertCannotRead.into(),
        Failure::Windows(_) | Failure::Refused => Text::ConvertMediaFailed.into(),
    }
}

/// The picture of the MP4 made from a video with this picture: never
/// larger than the quality allows, never larger than it was unless it
/// was tiny, in the same proportions, and with as many bits as its size
/// and speed need.
///
/// The quality limits the long and the short side, whichever way the
/// video stands, so a video that is stored on its side needs no care.
fn picture(frame: Frame, quality: Quality) -> Picture {
    let (long, short) = quality.sides();
    let ratio = |limit: u32, side: u32| f64::from(limit) / f64::from(side.max(1));
    let (longest, shortest) = (frame.width.max(frame.height), frame.width.min(frame.height));
    let scale = ratio(long, longest)
        .min(ratio(short, shortest))
        .min(1.0)
        .max(ratio(VIDEO_SIDE_MIN, shortest));
    // The encoder takes even sizes only.
    let even = |side: u32| {
        let scaled = (f64::from(side) * scale / 2.0).round() as u32 * 2;
        scaled.clamp(VIDEO_SIDE_MIN, long)
    };
    let (width, height) = (even(frame.width), even(frame.height));

    let known = frame.rate.is_finite() && frame.rate >= 1.0;
    let rate = if known {
        frame.rate
    } else {
        VIDEO_RATE_DEFAULT
    };
    let rate = rate.min(VIDEO_RATE_MAX);
    let bits = f64::from(width) * f64::from(height) * rate * quality.bits_per_pixel();
    Picture {
        width,
        height,
        bitrate: (bits as u32).clamp(VIDEO_BITRATE_MIN, VIDEO_BITRATE_MAX),
        // In thousandths, which holds the rates of television exactly
        // enough.
        rate: ((rate * 1_000.0).round() as u32, 1_000),
    }
}
