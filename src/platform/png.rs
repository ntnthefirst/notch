//! PNG files in memory, packed and unpacked by the imaging component of
//! Windows.
//!
//! Bytes in, bytes out: no file, no window, and nothing of the clipboard.
//! Pixels pass in strips of rows, so that a large picture never needs a
//! second copy of itself in memory.

use std::marker::PhantomData;

use windows::Win32::Foundation::{
    E_INVALIDARG, E_OUTOFMEMORY, WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
    WINCODEC_ERR_UNSUPPORTEDPIXELFORMAT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICBitmapEncoder, IWICBitmapFrameEncode, IWICFormatConverter, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapEncoderNoCache, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, Result};

use super::com::{Apartment, Threading};
use crate::clipboard::pixels::BYTES_PER_PIXEL;

/// What packing and unpacking need. Make one where the work is done and
/// let it go afterwards: it keeps the imaging component loaded.
pub struct Codec {
    wic: IWICImagingFactory,
    // Declared last, so COM stays usable until the factory is gone.
    _com: Apartment,
}

impl Codec {
    pub fn new() -> Result<Self> {
        let com = Apartment::enter(Threading::Single)?;
        // SAFETY: COM is initialised on this thread, by `com` above, and
        // the class id is a valid GUID.
        let wic =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }?;
        Ok(Self { wic, _com: com })
    }

    /// Opens a PNG file that is held in memory. Anything else, also
    /// another kind of picture, is refused.
    pub fn open<'a>(&'a self, png: &'a [u8]) -> Result<Reader<'a>> {
        let (mut width, mut height) = (0_u32, 0_u32);
        // SAFETY: every object is a live COM object and every pointer is
        // to a local that outlives its call. The stream reads from `png`
        // without copying it; the lifetime of the reader keeps those
        // bytes borrowed for as long as anything can read from them.
        let pixels = unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(png)?;
            let decoder = self.wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            if decoder.GetContainerFormat()? != GUID_ContainerFormatPng {
                return Err(Error::from(WINCODEC_ERR_UNKNOWNIMAGEFORMAT));
            }
            let frame = decoder.GetFrame(0)?;
            frame.GetSize(&mut width, &mut height)?;
            // Whatever the file stores, the rows come out as blue, green,
            // red and alpha, with the colour not scaled by the alpha.
            let pixels = self.wic.CreateFormatConverter()?;
            pixels.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            pixels
        };
        Ok(Reader {
            pixels,
            width,
            height,
            _source: PhantomData,
        })
    }

    /// Starts a PNG file for a picture of this size.
    pub fn writer(&self, width: u32, height: u32) -> Result<Writer<'_>> {
        let stride = row_len(width)?;
        if height == 0 {
            return Err(Error::from(E_INVALIDARG));
        }
        // SAFETY: with no initial content the call has no preconditions.
        let stream = unsafe { SHCreateMemStream(None) }.ok_or(Error::from(E_OUTOFMEMORY))?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        // SAFETY: every object is a live COM object and every pointer is
        // to a local that outlives its call. The calls follow the order
        // the component requires: initialise the encoder, then set up
        // one frame.
        let (encoder, frame) = unsafe {
            let encoder = self
                .wic
                .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or(Error::from(E_OUTOFMEMORY))?;
            frame.Initialize(None)?;
            frame.SetSize(width, height)?;
            frame.SetPixelFormat(&mut format)?;
            (encoder, frame)
        };
        // The encoder may answer with another format that it would rather
        // write. The rows it gets are in this one.
        if format != GUID_WICPixelFormat32bppBGRA {
            return Err(Error::from(WINCODEC_ERR_UNSUPPORTEDPIXELFORMAT));
        }
        Ok(Writer {
            stream,
            encoder,
            frame,
            stride,
            _codec: PhantomData,
        })
    }
}

/// Bytes of one row of pixels.
fn row_len(width: u32) -> Result<u32> {
    u32::try_from(BYTES_PER_PIXEL)
        .ok()
        .and_then(|pixel| width.checked_mul(pixel))
        .filter(|len| *len > 0)
        .ok_or(Error::from(E_INVALIDARG))
}

/// An opened PNG file, read in strips of rows.
pub struct Reader<'a> {
    pixels: IWICFormatConverter,
    width: u32,
    height: u32,
    // The decoder reads from the caller's bytes, and needs the codec's
    // COM setup, for as long as it lives.
    _source: PhantomData<&'a [u8]>,
}

impl Reader<'_> {
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Fills `out` with whole rows, starting at row `first` counted from
    /// the top: four bytes a pixel, blue, green, red, alpha. Ask for the
    /// rows from top to bottom; going back makes the decoder start over.
    pub fn rows(&self, first: u32, out: &mut [u8]) -> Result<()> {
        let stride = row_len(self.width)?;
        let invalid = || Error::from(E_INVALIDARG);
        let count = out.len() / stride as usize;
        let strip = WICRect {
            X: 0,
            Y: i32::try_from(first).map_err(|_| invalid())?,
            Width: i32::try_from(self.width).map_err(|_| invalid())?,
            Height: i32::try_from(count).map_err(|_| invalid())?,
        };
        // SAFETY: the converter is a live COM object and `strip` outlives
        // the call. The component checks the strip against the picture
        // and against the length of `out`, which it is given.
        unsafe { self.pixels.CopyPixels(&strip, stride, out) }
    }
}

/// A PNG file being written, fed in strips of rows.
pub struct Writer<'a> {
    stream: IStream,
    encoder: IWICBitmapEncoder,
    frame: IWICBitmapFrameEncode,
    stride: u32,
    // The encoder needs the codec's COM setup for as long as it lives.
    _codec: PhantomData<&'a Codec>,
}

impl Writer<'_> {
    /// Adds whole rows, the next ones from the top: four bytes a pixel,
    /// blue, green, red, alpha.
    pub fn rows(&mut self, bgra: &[u8]) -> Result<()> {
        let count = u32::try_from(bgra.len() / self.stride as usize)
            .map_err(|_| Error::from(E_INVALIDARG))?;
        // SAFETY: the frame is a live COM object. The component checks
        // the number of rows against the length of `bgra`, which it is
        // given, and against the size of the picture.
        unsafe { self.frame.WritePixels(count, self.stride, bgra) }
    }

    /// Ends the file and hands it over. Fails when rows are missing.
    pub fn finish(self) -> Result<Vec<u8>> {
        // SAFETY: both are live COM objects, committed in the order the
        // component requires: the frame, then the encoder.
        unsafe {
            self.frame.Commit()?;
            self.encoder.Commit()?;
        }
        read_all(&self.stream)
    }
}

/// Everything written to a memory stream so far.
fn read_all(stream: &IStream) -> Result<Vec<u8>> {
    let mut length = 0_u64;
    // SAFETY: the stream is a live COM object and `length` is valid for
    // the write.
    unsafe {
        stream.Seek(0, STREAM_SEEK_END, Some(&mut length))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
    }
    let wanted = u32::try_from(length).map_err(|_| Error::from(E_OUTOFMEMORY))?;
    let mut bytes = vec![0_u8; wanted as usize];
    let mut read = 0_u32;
    // SAFETY: the buffer holds `wanted` bytes, which is what the call may
    // write at most, and `read` is valid for the write.
    unsafe { stream.Read(bytes.as_mut_ptr().cast(), wanted, Some(&mut read)) }.ok()?;
    bytes.truncate(read as usize);
    Ok(bytes)
}

#[cfg(test)]
mod tests;
