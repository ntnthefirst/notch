//! Sound and video into other formats, through the transcoder that comes
//! with Windows (`Windows.Media.Transcoding`). Windows brings the codecs.
//! The graphics card is kept out of it, see [`prepare`]. Nothing is shown
//! or played.
//!
//! Every call here waits for Windows to finish, so the calling thread
//! must be in a multithreaded apartment; in any other, waiting would
//! hang.

#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

use std::path::{self, Path};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use windows::Foundation::{AsyncActionProgressHandler, AsyncStatus};
use windows::Media::Core::{CodecCategory, CodecKind, CodecQuery, CodecSubtypes};
use windows::Media::MediaProperties::{
    AudioEncodingQuality, MediaEncodingProfile, VideoEncodingProperties, VideoEncodingQuality,
};
use windows::Media::Transcoding::{
    MediaTranscoder, PrepareTranscodeResult, TranscodeFailureReason,
};
use windows::Storage::StorageFile;
use windows::Win32::Foundation::{ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL};
use windows::core::{Error, HRESULT, HSTRING, Result};

use crate::theme::convert::{MEDIA_POLL, PROCESS_KILL_WAIT};

/// Why a file was not transcoded.
#[derive(Debug)]
pub enum Failure {
    /// Windows has no part that reads the source, or none that writes
    /// what was asked.
    NoCodec,
    /// The disk the result goes to is full.
    DiskFull,
    /// Windows knows the formats but will not do this conversion.
    Refused,
    /// The caller asked to stop.
    Stopped,
    Windows(Error),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let full = [ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL];
        if full.iter().any(|code| error.code() == code.to_hresult()) {
            Self::DiskFull
        } else if is_codec_missing(error.code()) {
            Self::NoCodec
        } else {
            Self::Windows(error)
        }
    }
}

/// The ways Windows says that it cannot read or write a kind of sound
/// or video: an unknown stream, an unknown file type, no decoder.
fn is_codec_missing(code: HRESULT) -> bool {
    const UNSUPPORTED: [u32; 4] = [0xc00d_36c4, 0xc00d_36b4, 0xc00d_5212, 0xc00d_36fa];
    UNSUPPORTED.contains(&(code.0 as u32))
}

/// What Windows can pack sound and video with on this PC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Encoders {
    /// The transcoder itself is there. It writes plain sound unaided.
    pub transcoder: bool,
    pub h264: bool,
    pub aac: bool,
    pub mp3: bool,
    pub flac: bool,
}

/// Asks Windows which encoders are installed. Nothing is started for it.
pub fn encoders() -> Encoders {
    let Ok(query) = CodecQuery::new() else {
        return Encoders::default();
    };
    let has = |kind: CodecKind, subtype: Result<HSTRING>| {
        let found = subtype
            .and_then(|subtype| query.FindAllAsync(kind, CodecCategory::Encoder, &subtype))
            .and_then(|search| search.get())
            .and_then(|found| found.Size());
        found.is_ok_and(|count| count > 0)
    };
    Encoders {
        transcoder: MediaTranscoder::new().is_ok(),
        h264: has(CodecKind::Video, CodecSubtypes::VideoFormatH264()),
        aac: has(CodecKind::Audio, CodecSubtypes::AudioFormatAac()),
        mp3: has(CodecKind::Audio, CodecSubtypes::AudioFormatMP3()),
        flac: has(CodecKind::Audio, CodecSubtypes::AudioFormatFlac()),
    }
}

/// The picture of a video as it is stored. A phone stores what it films
/// upright on its side, with a note to turn it when played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Frames per second, or zero when the file does not say.
    pub rate: f64,
}

/// What a file of sound or video holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub video: Option<Frame>,
    pub sound: bool,
}

/// Looks into a file without playing it.
pub fn facts(path: &Path) -> std::result::Result<Facts, Failure> {
    let profile = MediaEncodingProfile::CreateFromFileAsync(&file(path)?)?.get()?;
    // A stream that is not there comes back as nothing, which is an
    // error to the caller here, or as a stream without a size.
    let video = profile.Video().ok().and_then(|video| frame(&video));
    let sound = profile
        .Audio()
        .and_then(|audio| audio.SampleRate())
        .is_ok_and(|rate| rate > 0);
    Ok(Facts { video, sound })
}

fn frame(video: &VideoEncodingProperties) -> Option<Frame> {
    let (width, height) = (video.Width().ok()?, video.Height().ok()?);
    if width == 0 || height == 0 {
        return None;
    }
    let ratio = video.FrameRate().ok()?;
    let (frames, seconds) = (ratio.Numerator().ok()?, ratio.Denominator().ok()?);
    let rate = if seconds == 0 {
        0.0
    } else {
        f64::from(frames) / f64::from(seconds)
    };
    Some(Frame {
        width,
        height,
        rate,
    })
}

/// The format sound is written in. The packed formats are given their
/// bits per second; the others keep every sample of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Mp3(u32),
    M4a(u32),
    Wav,
    Flac,
}

/// The picture of the MP4 that is written, measured the way the source
/// is stored. Windows turns a video that is stored on its side upright
/// while it converts, and swaps width and height by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Bits per second.
    pub bitrate: u32,
    /// Frames per second, as a whole number of frames in a whole number
    /// of seconds. Zero frames leaves the rate to Windows.
    pub rate: (u32, u32),
}

/// What to make of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// An MP4 with H.264 picture and AAC sound of this many bits per
    /// second.
    Mp4(Picture, u32),
    /// Sound alone. The picture of a video is left out.
    Sound(Sound),
}

/// Transcodes `source` into `destination`, a file that exists and is
/// empty. `keep_going` is told how far the work is, from 0 to 1, and
/// answers whether to go on.
pub fn transcode(
    source: &Path,
    destination: &Path,
    shape: Shape,
    keep_going: &mut dyn FnMut(f32) -> bool,
) -> std::result::Result<(), Failure> {
    let (source, destination) = (file(source)?, file(destination)?);
    let profile = profile(shape)?;
    let prepared = prepare(&source, &destination, &profile)?;
    let running = prepared.TranscodeAsync()?;
    let thousandths = Arc::new(AtomicU32::new(0));
    let reported = Arc::clone(&thousandths);
    // Windows reports in percent, on a thread of its own.
    running.SetProgress(&AsyncActionProgressHandler::new(move |_, percent: &f64| {
        reported.store((percent.clamp(0.0, 100.0) * 10.0) as u32, Ordering::Relaxed);
        Ok(())
    }))?;
    loop {
        match running.Status()? {
            AsyncStatus::Started => {}
            AsyncStatus::Completed => return Ok(()),
            AsyncStatus::Canceled => return Err(Failure::Stopped),
            _ => return Err(Error::from(running.ErrorCode()?).into()),
        }
        if !keep_going(thousandths.load(Ordering::Relaxed) as f32 / 1_000.0) {
            running.Cancel()?;
            // Windows lets go of the result a moment after it was told
            // to stop. Only then can what was written be removed.
            let deadline = Instant::now() + PROCESS_KILL_WAIT;
            while running.Status()? == AsyncStatus::Started && Instant::now() < deadline {
                std::thread::sleep(MEDIA_POLL);
            }
            return Err(Failure::Stopped);
        }
        std::thread::sleep(MEDIA_POLL);
    }
}

/// Sets the work up, to be done by the processor alone.
///
/// Left to itself, Windows loads the encoders of the graphics cards into
/// this process. They refuse a picture of a small or unusual size. And a
/// process that has drawn a PDF sometimes does not end: while it shuts
/// down, its last thread keeps waiting inside the graphics driver. With
/// those encoders used that happened in half of the test runs, without
/// them in one of ten. The encoder of Windows itself is slower on a long
/// video and refuses nothing.
fn prepare(
    source: &StorageFile,
    destination: &StorageFile,
    profile: &MediaEncodingProfile,
) -> std::result::Result<PrepareTranscodeResult, Failure> {
    let transcoder = MediaTranscoder::new()?;
    transcoder.SetHardwareAccelerationEnabled(false)?;
    let prepared = transcoder
        .PrepareFileTranscodeAsync(source, destination, profile)?
        .get()?;
    if prepared.CanTranscode()? {
        return Ok(prepared);
    }
    Err(match prepared.FailureReason()? {
        TranscodeFailureReason::CodecNotFound => Failure::NoCodec,
        _ => Failure::Refused,
    })
}

fn file(path: &Path) -> Result<StorageFile> {
    // Windows takes a full path only.
    let path = path::absolute(path).map_err(Error::from)?;
    StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()
}

/// What Windows is asked to write. Sound keeps the sample rate and the
/// channels of the source, as near as the format allows: the ready-made
/// qualities of Windows would turn music into 16 kHz mono or stretch it
/// to 48 kHz.
fn profile(shape: Shape) -> Result<MediaEncodingProfile> {
    let like_the_source = AudioEncodingQuality::Auto;
    let packed = |profile: MediaEncodingProfile, bitrate: u32| {
        profile.Audio()?.SetBitrate(bitrate)?;
        Ok(profile)
    };
    match shape {
        Shape::Sound(Sound::Mp3(bitrate)) => {
            packed(MediaEncodingProfile::CreateMp3(like_the_source)?, bitrate)
        }
        Shape::Sound(Sound::M4a(bitrate)) => {
            packed(MediaEncodingProfile::CreateM4a(like_the_source)?, bitrate)
        }
        Shape::Sound(Sound::Wav) => MediaEncodingProfile::CreateWav(like_the_source),
        Shape::Sound(Sound::Flac) => MediaEncodingProfile::CreateFlac(like_the_source),
        Shape::Mp4(picture, bitrate) => {
            // The size of the ready-made profile is replaced below; it
            // only brings the right codecs and container.
            let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)?;
            let sound = MediaEncodingProfile::CreateM4a(like_the_source)?.Audio()?;
            sound.SetBitrate(bitrate)?;
            profile.SetAudio(&sound)?;
            let video = profile.Video()?;
            video.SetWidth(picture.width)?;
            video.SetHeight(picture.height)?;
            video.SetBitrate(picture.bitrate)?;
            if picture.rate.0 > 0 && picture.rate.1 > 0 {
                let rate = video.FrameRate()?;
                rate.SetNumerator(picture.rate.0)?;
                rate.SetDenominator(picture.rate.1)?;
            }
            Ok(profile)
        }
    }
}
