//! Reading frames from a camera through `MediaCapture`. Video only: the
//! microphone is not opened. The camera is shared, read-only, so a call
//! that uses it goes on undisturbed.

use windows::Foundation::IClosable;
use windows::Graphics::Imaging::SoftwareBitmap;
use windows::Media::Capture::Frames::{MediaFrameReader, MediaFrameSource, MediaFrameSourceKind};
use windows::Media::Capture::{
    MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference,
    MediaCaptureSharingMode, StreamingCaptureMode,
};
use windows::Storage::Streams::{Buffer, DataReader};
use windows::core::{HSTRING, Interface, Result};

/// The pixel format asked of the camera.
const BGRA8: &str = "Bgra8";
const E_ACCESSDENIED: i32 = 0x8007_0005_u32 as i32;

/// Why the camera cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NoCamera,
    Denied,
    Failed(i32),
}

impl From<windows::core::Error> for Refused {
    fn from(error: windows::core::Error) -> Self {
        match error.code().0 {
            E_ACCESSDENIED => Self::Denied,
            code => Self::Failed(code),
        }
    }
}

/// One picture as the camera gave it: rows from the top, four bytes per
/// pixel in the order blue, green, red, unused.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// A camera that is on, from [`Capture::open`] until it is dropped. The
/// thread that uses it has to be in a multi-threaded apartment.
pub struct Capture {
    capture: MediaCapture,
    reader: MediaFrameReader,
}

impl Capture {
    pub fn open() -> std::result::Result<Self, Refused> {
        let capture = MediaCapture::new()?;
        let settings = MediaCaptureInitializationSettings::new()?;
        settings.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
        settings.SetSharingMode(MediaCaptureSharingMode::SharedReadOnly)?;
        settings.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
        capture.InitializeWithSettingsAsync(&settings)?.get()?;
        let source = colour_source(&capture)?.ok_or(Refused::NoCamera)?;
        let reader = capture
            .CreateFrameReaderWithSubtypeAsync(&source, &HSTRING::from(BGRA8))?
            .get()?;
        reader.StartAsync()?.get()?;
        Ok(Self { capture, reader })
    }

    /// The newest frame, when one came in since the last call.
    pub fn frame(&self) -> std::result::Result<Option<Frame>, Refused> {
        // Windows answers with nothing, which reads as an error, while no
        // new frame is there.
        let Ok(latest) = self.reader.TryAcquireLatestFrame() else {
            return Ok(None);
        };
        let Ok(bitmap) = latest
            .VideoMediaFrame()
            .and_then(|video| video.SoftwareBitmap())
        else {
            return Ok(None);
        };
        let frame = copy(&bitmap);
        close(&bitmap);
        close(&latest);
        Ok(Some(frame?))
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // A camera that will not stop is still let go of by closing it.
        if let Ok(stopping) = self.reader.StopAsync() {
            let _ = stopping.get();
        }
        close(&self.reader);
        close(&self.capture);
    }
}

fn colour_source(capture: &MediaCapture) -> Result<Option<MediaFrameSource>> {
    for pair in capture.FrameSources()? {
        let source = pair.Value()?;
        if source.Info()?.SourceKind()? == MediaFrameSourceKind::Color {
            return Ok(Some(source));
        }
    }
    Ok(None)
}

fn copy(bitmap: &SoftwareBitmap) -> Result<Frame> {
    let width = u32::try_from(bitmap.PixelWidth()?).unwrap_or(0);
    let height = u32::try_from(bitmap.PixelHeight()?).unwrap_or(0);
    let length = width.saturating_mul(height).saturating_mul(4);
    let buffer = Buffer::Create(length)?;
    bitmap.CopyToBuffer(&buffer)?;
    let mut bgra = vec![0; length as usize];
    DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bgra)?;
    Ok(Frame {
        width,
        height,
        bgra,
    })
}

/// Lets go of what an object holds now rather than when it is dropped.
fn close(object: &impl Interface) {
    if let Ok(closable) = object.cast::<IClosable>() {
        // There is nothing to do about an object that will not close.
        let _ = closable.Close();
    }
}
