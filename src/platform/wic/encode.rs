//! Handing a picture to an encoder, strip by strip, so a large picture
//! never sits in memory as a whole and the work can be stopped halfway.

use std::path::Path;
use std::ptr::null;

use windows::Win32::Foundation::{BOOL, E_FAIL, E_OUTOFMEMORY, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::{
    GUID_ContainerFormatBmp, GUID_ContainerFormatGif, GUID_ContainerFormatJpeg,
    GUID_ContainerFormatPng, GUID_ContainerFormatTiff, GUID_WICPixelFormat8bppGray,
    GUID_WICPixelFormat8bppIndexed, GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGRA,
    IWICBitmapEncoder, IWICBitmapFrameEncode, IWICBitmapSource, IWICImagingFactory,
    IWICPixelFormatInfo, WICBitmapDitherTypeErrorDiffusion, WICBitmapEncoderNoCache,
    WICBitmapPaletteTypeCustom, WICConvertBitmapSource, WICRect,
};
use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
use windows::Win32::System::Com::{IStream, STREAM_SEEK_END, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, GUID, HSTRING, Interface, PWSTR, Result, VARIANT};

use super::{Failure, Picture, Pixels, pixels};
use crate::theme::convert::{GIF_ALPHA_THRESHOLD, GIF_COLOURS, STRIP_BYTES};

/// A picture format that can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Jpeg,
    Png,
    Bmp,
    Tiff,
    Gif,
}

impl Container {
    pub(super) const fn guid(self) -> GUID {
        match self {
            Self::Jpeg => GUID_ContainerFormatJpeg,
            Self::Png => GUID_ContainerFormatPng,
            Self::Bmp => GUID_ContainerFormatBmp,
            Self::Tiff => GUID_ContainerFormatTiff,
            Self::Gif => GUID_ContainerFormatGif,
        }
    }

    /// Whether a picture with transparency has to be put on white first.
    const fn is_opaque(self) -> bool {
        matches!(self, Self::Jpeg | Self::Bmp)
    }
}

/// How to write a picture.
#[derive(Clone, Copy, Debug)]
pub struct Encoding {
    pub container: Container,
    /// Quality in percent. Only JPEG has one.
    pub quality: u8,
}

pub(super) fn to_file(
    picture: &Picture,
    path: &Path,
    encoding: Encoding,
    keep_going: &mut dyn FnMut(f32) -> bool,
) -> std::result::Result<(), Failure> {
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: the name is a valid null-terminated string that outlives
    // the call, and the stream is ours.
    let stream: IStream = unsafe {
        let stream = picture.factory.CreateStream()?;
        stream.InitializeFromFilename(&name, GENERIC_WRITE.0)?;
        stream.cast()?
    };
    encode(picture, &stream, encoding, keep_going)
}

pub(super) fn to_jpeg_bytes(
    picture: &Picture,
    quality: u8,
    keep_going: &mut dyn FnMut(f32) -> bool,
) -> std::result::Result<Vec<u8>, Failure> {
    // SAFETY: a stream in memory with no initial content.
    let stream = unsafe { SHCreateMemStream(None) }.ok_or(Error::from(E_OUTOFMEMORY))?;
    let container = Container::Jpeg;
    encode(
        picture,
        &stream,
        Encoding { container, quality },
        keep_going,
    )?;
    Ok(read_all(&stream)?)
}

fn read_all(stream: &IStream) -> Result<Vec<u8>> {
    let mut size = 0;
    // SAFETY: `size` is a valid place for the position at the end.
    unsafe {
        stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
    }
    let mut bytes = vec![0_u8; usize::try_from(size).map_err(|_| Error::from(E_OUTOFMEMORY))?];
    let mut filled = 0;
    while filled < bytes.len() {
        let rest = &mut bytes[filled..];
        let wanted = u32::try_from(rest.len()).unwrap_or(u32::MAX);
        let mut got = 0;
        // SAFETY: `rest` is valid for writing `wanted` bytes.
        unsafe { stream.Read(rest.as_mut_ptr().cast(), wanted, Some(&mut got)) }.ok()?;
        if got == 0 {
            return Err(E_FAIL.into());
        }
        filled += got as usize;
    }
    Ok(bytes)
}

fn encode(
    picture: &Picture,
    sink: &IStream,
    encoding: Encoding,
    keep_going: &mut dyn FnMut(f32) -> bool,
) -> std::result::Result<(), Failure> {
    let flatten = picture.look.pixels == Pixels::Alpha && encoding.container.is_opaque();
    let source = picture.upright(flatten)?;
    let (encoder, frame) = new_frame(picture, sink, encoding)?;
    let strips = if flatten {
        on_white(&frame, source)?
    } else if encoding.container == Container::Gif {
        indexed(picture, &frame, &source)?
    } else {
        direct(picture, &frame, source, encoding.container)?
    };
    if picture.look.same_model && !picture.profiles.is_empty() {
        // Not every format can carry a colour profile. Then it goes
        // without, which is what any other program would do too.
        // SAFETY: the slice holds valid colour contexts.
        let _ = unsafe { frame.SetColorContexts(&picture.profiles) };
    }
    strips.write(&frame, picture.size(), keep_going)?;
    // SAFETY: plain calls that finish the frame and then the file.
    unsafe {
        frame.Commit()?;
        encoder.Commit()?;
    }
    Ok(())
}

fn new_frame(
    picture: &Picture,
    sink: &IStream,
    encoding: Encoding,
) -> Result<(IWICBitmapEncoder, IWICBitmapFrameEncode)> {
    let (width, height) = picture.size();
    let (dpi_x, dpi_y) = picture.dpi();
    // SAFETY: the GUID is valid, the out pointers are valid for the call
    // and every object is ours.
    unsafe {
        let encoder = picture
            .factory
            .CreateEncoder(&encoding.container.guid(), null())?;
        encoder.Initialize(sink, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let frame = frame.ok_or(Error::from(E_FAIL))?;
        if let (Container::Jpeg, Some(options)) = (encoding.container, &options) {
            set_quality(options, encoding.quality)?;
        }
        frame.Initialize(options.as_ref())?;
        frame.SetSize(width, height)?;
        if dpi_x > 0.0 && dpi_y > 0.0 {
            frame.SetResolution(dpi_x, dpi_y)?;
        }
        Ok((encoder, frame))
    }
}

fn set_quality(options: &IPropertyBag2, quality: u8) -> Result<()> {
    let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
    let property = PROPBAG2 {
        pstrName: PWSTR(name.as_mut_ptr()),
        ..Default::default()
    };
    let value = VARIANT::from(f32::from(quality.min(100)) / 100.0);
    // SAFETY: one property and one value, both alive for the call. The
    // name is null-terminated.
    unsafe { options.Write(1, &property, &value) }
}

/// Pixels on their way to an encoder.
struct Strips {
    source: IWICBitmapSource,
    bits_per_pixel: u32,
    flatten: bool,
}

/// The picture as it is worked on, which is a format the encoder writes.
fn direct(
    picture: &Picture,
    frame: &IWICBitmapFrameEncode,
    source: IWICBitmapSource,
    container: Container,
) -> Result<Strips> {
    let wanted = match picture.look.pixels {
        // A bitmap file knows grey only as a palette. Plain colour holds
        // the same picture and needs none.
        Pixels::Grey if container == Container::Bmp => GUID_WICPixelFormat24bppBGR,
        Pixels::Grey => GUID_WICPixelFormat8bppGray,
        Pixels::Colour => GUID_WICPixelFormat24bppBGR,
        Pixels::Alpha => GUID_WICPixelFormat32bppBGRA,
    };
    let mut format = wanted;
    // SAFETY: `format` is valid for the call, which may replace it by the
    // nearest format the encoder can write.
    unsafe { frame.SetPixelFormat(&mut format) }?;
    if format != wanted {
        return Err(E_FAIL.into());
    }
    // SAFETY: the format is a valid GUID and the source is alive. This
    // costs nothing when the source already has the format.
    let source = unsafe { WICConvertBitmapSource(&format, &source) }?;
    let bits_per_pixel = bits_per_pixel(&picture.factory, &format)?;
    Ok(Strips {
        source,
        bits_per_pixel,
        flatten: false,
    })
}

/// A picture with transparency for a format without: put on white.
fn on_white(frame: &IWICBitmapFrameEncode, source: IWICBitmapSource) -> Result<Strips> {
    let mut format = GUID_WICPixelFormat24bppBGR;
    // SAFETY: `format` is valid for the call.
    unsafe { frame.SetPixelFormat(&mut format) }?;
    if format != GUID_WICPixelFormat24bppBGR {
        return Err(E_FAIL.into());
    }
    Ok(Strips {
        source,
        bits_per_pixel: 32,
        flatten: true,
    })
}

/// The picture in at most 256 colours, picked from the picture itself.
fn indexed(
    picture: &Picture,
    frame: &IWICBitmapFrameEncode,
    source: &IWICBitmapSource,
) -> Result<Strips> {
    let transparent = BOOL::from(picture.look.pixels == Pixels::Alpha);
    let mut format = GUID_WICPixelFormat8bppIndexed;
    // SAFETY: every object is ours and alive, and `format` is valid for
    // the call.
    let source = unsafe {
        let palette = picture.factory.CreatePalette()?;
        palette.InitializeFromBitmap(source, GIF_COLOURS, transparent)?;
        let converter = picture.factory.CreateFormatConverter()?;
        converter.Initialize(
            source,
            &format,
            WICBitmapDitherTypeErrorDiffusion,
            &palette,
            GIF_ALPHA_THRESHOLD,
            WICBitmapPaletteTypeCustom,
        )?;
        frame.SetPixelFormat(&mut format)?;
        frame.SetPalette(&palette)?;
        converter.cast()?
    };
    if format != GUID_WICPixelFormat8bppIndexed {
        return Err(E_FAIL.into());
    }
    Ok(Strips {
        source,
        bits_per_pixel: 8,
        flatten: false,
    })
}

fn bits_per_pixel(factory: &IWICImagingFactory, format: &GUID) -> Result<u32> {
    // SAFETY: the format is a valid GUID; the calls only read.
    unsafe {
        let info: IWICPixelFormatInfo = factory.CreateComponentInfo(format)?.cast()?;
        info.GetBitsPerPixel()
    }
}

impl Strips {
    fn write(
        &self,
        frame: &IWICBitmapFrameEncode,
        (width, height): (u32, u32),
        keep_going: &mut dyn FnMut(f32) -> bool,
    ) -> std::result::Result<(), Failure> {
        let stride = (width as usize * self.bits_per_pixel as usize).div_ceil(8);
        let stride_u32 = u32::try_from(stride).map_err(|_| Error::from(E_OUTOFMEMORY))?;
        let rows_per_strip = (STRIP_BYTES / stride.max(1)).clamp(1, height as usize) as u32;
        let mut strip = vec![0_u8; stride * rows_per_strip as usize];
        let mut flat = Vec::new();
        let mut row = 0;
        while row < height {
            let rows = rows_per_strip.min(height - row);
            let area = WICRect {
                X: 0,
                Y: row as i32,
                Width: width as i32,
                Height: rows as i32,
            };
            let pixels = &mut strip[..stride * rows as usize];
            // SAFETY: the area lies inside the picture and `pixels` holds
            // exactly its rows at this stride.
            unsafe { self.source.CopyPixels(&area, stride_u32, pixels) }?;
            if self.flatten {
                pixels::flatten_on_white(pixels, &mut flat);
                // SAFETY: `flat` holds `rows` rows of three bytes a pixel.
                unsafe { frame.WritePixels(rows, width * 3, &flat) }?;
            } else {
                // SAFETY: `pixels` holds `rows` rows at this stride.
                unsafe { frame.WritePixels(rows, stride_u32, pixels) }?;
            }
            row += rows;
            if !keep_going(row as f32 / height as f32) {
                return Err(Failure::Stopped);
            }
        }
        Ok(())
    }
}
