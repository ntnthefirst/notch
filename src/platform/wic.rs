//! Pictures through the Windows Imaging Component.
//!
//! Whatever codec is installed is used for reading, so HEIC, WebP, AVIF
//! and camera formats work when Windows has them. A picture is brought to
//! eight bits per channel in grey, colour or colour with transparency,
//! stood upright, and handed to the encoder in strips.
//!
//! Everything here needs COM on the calling thread: keep a
//! [`super::com::Apartment`] alive around it.

mod encode;
pub mod pixels;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

use std::path::Path;

use windows::Win32::Foundation::{E_FAIL, GENERIC_READ};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_ContainerFormatTiff,
    GUID_WICPixelFormat8bppGray, GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGRA,
    GUID_WICPixelFormat32bppPBGRA, IWICBitmapFrameDecode, IWICBitmapSource, IWICColorContext,
    IWICImagingFactory, IWICPixelFormatInfo2, WICBitmapCacheOnLoad,
    WICBitmapInterpolationModeHighQualityCubic, WICBitmapTransformFlipHorizontal,
    WICBitmapTransformOptions, WICBitmapTransformRotate0, WICBitmapTransformRotate90,
    WICBitmapTransformRotate180, WICBitmapTransformRotate270, WICColorContextProfile,
    WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
    WICPixelFormatNumericRepresentationIndexed,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{Error, GUID, HSTRING, Interface, PROPVARIANT, Result, w};

pub use self::encode::{Container, Encoding};
use self::pixels::Turn;

/// Why a picture was not written.
#[derive(Debug)]
pub enum Failure {
    /// The caller asked to stop.
    Stopped,
    Windows(Error),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Windows(error)
    }
}

/// The imaging component itself, for the code of this folder and for
/// whatever else packs pictures. Needs COM on the calling thread.
pub(crate) fn factory() -> Result<IWICImagingFactory> {
    // SAFETY: creating a COM object has no preconditions beyond COM
    // being initialised, without which the call fails cleanly.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// The way in to the imaging component.
pub struct Imaging {
    factory: IWICImagingFactory,
}

impl Imaging {
    pub fn new() -> Result<Self> {
        Ok(Self {
            factory: factory()?,
        })
    }

    /// Opens the first frame of a picture file. Fails when no installed
    /// codec knows the file.
    pub fn open(&self, path: &Path) -> Result<Picture> {
        let name = HSTRING::from(path.as_os_str());
        // SAFETY: the name is a valid null-terminated string that
        // outlives the call. The file is opened for reading only.
        let decoder = unsafe {
            self.factory.CreateDecoderFromFilename(
                &name,
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
        }?;
        // SAFETY: plain calls on the decoder we own.
        let (frame, container) = unsafe { (decoder.GetFrame(0)?, decoder.GetContainerFormat()?) };
        let mut size = (0, 0);
        let mut dpi = (0.0, 0.0);
        // SAFETY: the out pointers are valid for the calls. A picture
        // without a resolution keeps the zeroes.
        let format = unsafe {
            frame.GetSize(&mut size.0, &mut size.1)?;
            let _ = frame.GetResolution(&mut dpi.0, &mut dpi.1);
            frame.GetPixelFormat()?
        };
        if size.0 == 0 || size.1 == 0 {
            return Err(E_FAIL.into());
        }
        // Only these two say which side is up with a tag. Newer formats
        // carry the turn in the picture itself and come out upright.
        let tagged = [GUID_ContainerFormatJpeg, GUID_ContainerFormatTiff].contains(&container);
        let turn = if tagged { turn_of(&frame) } else { Turn::NONE };
        let look = self.look(&frame, &format)?;
        let eight_bit = [GUID_WICPixelFormat8bppGray, GUID_WICPixelFormat24bppBGR];
        Ok(Picture {
            factory: self.factory.clone(),
            profiles: self.profiles(&frame),
            plain_jpeg: container == GUID_ContainerFormatJpeg
                && turn == Turn::NONE
                && eight_bit.contains(&format),
            source: frame.cast()?,
            stored: size,
            scaled: None,
            dpi,
            turn,
            look,
        })
    }

    fn look(&self, frame: &IWICBitmapFrameDecode, format: &GUID) -> Result<Look> {
        // SAFETY: the format is a valid GUID; the calls only read.
        let (channels, indexed, transparency) = unsafe {
            let info: IWICPixelFormatInfo2 = self.factory.CreateComponentInfo(format)?.cast()?;
            let indexed =
                info.GetNumericRepresentation()? == WICPixelFormatNumericRepresentationIndexed;
            (
                info.GetChannelCount()?,
                indexed,
                info.SupportsTransparency()?.as_bool(),
            )
        };
        let alpha = if indexed {
            // SAFETY: the palette is ours and the frame fills it in.
            unsafe {
                let palette = self.factory.CreatePalette()?;
                frame.CopyPalette(&palette)?;
                palette.HasAlpha()?.as_bool()
            }
        } else {
            transparency
        };
        let pixels = if alpha {
            Pixels::Alpha
        } else if channels == 1 && !indexed {
            Pixels::Grey
        } else {
            Pixels::Colour
        };
        // A palette holds red, green and blue, whatever its index is.
        let colours = if indexed {
            3
        } else {
            channels.saturating_sub(u32::from(transparency))
        };
        let same_model = colours == if pixels == Pixels::Grey { 1 } else { 3 };
        Ok(Look { pixels, same_model })
    }

    /// The colour profiles of a frame, or none when it has none or they
    /// cannot be read.
    fn profiles(&self, frame: &IWICBitmapFrameDecode) -> Vec<Option<IWICColorContext>> {
        let mut count = 0;
        // SAFETY: with no room for contexts the call only counts them.
        // Some codecs also complain about the missing room, so only the
        // count is looked at.
        let _ = unsafe { frame.GetColorContexts(&mut [], &mut count) };
        let mut profiles: Vec<Option<IWICColorContext>> = (0..count)
            // SAFETY: creating an empty colour context has no preconditions.
            .map(|_| unsafe { self.factory.CreateColorContext() }.ok())
            .collect();
        let ready = profiles.iter().all(Option::is_some);
        // SAFETY: the slice holds `count` contexts for the frame to fill.
        if !ready || unsafe { frame.GetColorContexts(&mut profiles, &mut count) }.is_err() {
            return Vec::new();
        }
        profiles.truncate(count as usize);
        profiles
    }
}

/// The orientation tag of a frame as a turn; upright when there is none.
fn turn_of(frame: &IWICBitmapFrameDecode) -> Turn {
    let mut tag = PROPVARIANT::default();
    // SAFETY: the name is a constant string and `tag` is a valid, empty
    // value for the reader to fill in.
    let read = unsafe {
        frame
            .GetMetadataQueryReader()
            .and_then(|reader| reader.GetMetadataByName(w!("System.Photo.Orientation"), &mut tag))
    };
    match read {
        Ok(()) => Turn::from_tag(u16::try_from(&tag).unwrap_or(1)),
        Err(_) => Turn::NONE,
    }
}

/// The form a picture is worked on in: always eight bits per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pixels {
    Grey,
    Colour,
    /// Colour with transparency.
    Alpha,
}

#[derive(Clone, Copy, Debug)]
struct Look {
    pixels: Pixels,
    /// Whether the working form has the colour model of the file, so its
    /// colour profile still describes the pixels.
    same_model: bool,
}

/// An opened picture.
pub struct Picture {
    factory: IWICImagingFactory,
    source: IWICBitmapSource,
    /// Width and height as stored, before any turn.
    stored: (u32, u32),
    /// The stored size to scale to, when the picture is made smaller.
    scaled: Option<(u32, u32)>,
    dpi: (f64, f64),
    turn: Turn,
    look: Look,
    profiles: Vec<Option<IWICColorContext>>,
    plain_jpeg: bool,
}

impl Picture {
    /// Width and height in pixels as the picture will be written: upright
    /// and after any shrinking.
    pub fn size(&self) -> (u32, u32) {
        self.turn.apply(self.scaled.unwrap_or(self.stored))
    }

    /// Dots per inch, across and down, of the upright picture. Zero when
    /// the file does not say.
    pub fn dpi(&self) -> (f64, f64) {
        if self.turn.swaps_sides() {
            (self.dpi.1, self.dpi.0)
        } else {
            self.dpi
        }
    }

    /// Whether the file is a JPEG that is already upright, in grey or
    /// plain colour, so its bytes can be used as they are.
    pub fn is_plain_jpeg(&self) -> bool {
        self.plain_jpeg
    }

    /// The colour profile the picture came with, when it has one that
    /// still describes the pixels as they will be written.
    pub fn profile(&self) -> Option<Vec<u8>> {
        let context = self.profiles.iter().flatten().next()?;
        if !self.look.same_model {
            return None;
        }
        // SAFETY: the buffers and the counter are valid for their calls.
        // The first call has no room and only says how many bytes there
        // are; whether it also complains about that differs per codec.
        unsafe {
            if context.GetType().ok()? != WICColorContextProfile {
                return None;
            }
            let mut length = 0;
            let _ = context.GetProfileBytes(&mut [], &mut length);
            let mut bytes = vec![0_u8; length as usize];
            context.GetProfileBytes(&mut bytes, &mut length).ok()?;
            Some(bytes)
        }
    }

    /// Shrinks the picture to fit inside this width and height, keeping
    /// its proportions. A picture that fits is left as it is.
    pub fn fit_within(&mut self, bounds: (u32, u32)) {
        let upright = self.turn.apply(self.stored);
        let fitted = pixels::fit(upright, bounds);
        // The turn swaps the sides back when it swapped them.
        self.scaled = (fitted != upright).then(|| self.turn.apply(fitted));
    }

    /// Writes the picture to a file, which is created or emptied.
    /// `keep_going` hears how far the work is, from 0 to 1, and stops it
    /// by answering `false`.
    pub fn save(
        &self,
        path: &Path,
        encoding: Encoding,
        keep_going: &mut dyn FnMut(f32) -> bool,
    ) -> std::result::Result<(), Failure> {
        encode::to_file(self, path, encoding, keep_going)
    }

    /// The picture as the bytes of a JPEG file.
    pub fn jpeg(
        &self,
        quality: u8,
        keep_going: &mut dyn FnMut(f32) -> bool,
    ) -> std::result::Result<Vec<u8>, Failure> {
        encode::to_jpeg_bytes(self, quality, keep_going)
    }

    /// The picture in its working form, scaled and upright. With
    /// `premultiplied`, transparent pixels come with their colours
    /// already multiplied by alpha.
    fn upright(&self, premultiplied: bool) -> Result<IWICBitmapSource> {
        let alpha = self.look.pixels == Pixels::Alpha;
        // Scaling straight alpha would let the colour of invisible pixels
        // bleed into the visible ones, so scaling is done premultiplied.
        let scale_premultiplied = alpha && self.scaled.is_some();
        let format = match self.look.pixels {
            Pixels::Grey => GUID_WICPixelFormat8bppGray,
            Pixels::Colour => GUID_WICPixelFormat24bppBGR,
            Pixels::Alpha if premultiplied || scale_premultiplied => GUID_WICPixelFormat32bppPBGRA,
            Pixels::Alpha => GUID_WICPixelFormat32bppBGRA,
        };
        // SAFETY: the format is a valid GUID and the source is alive.
        let mut source = unsafe { WICConvertBitmapSource(&format, &self.source) }?;
        if let Some((width, height)) = self.scaled {
            // SAFETY: plain calls on objects we own.
            source = unsafe {
                let scaler = self.factory.CreateBitmapScaler()?;
                let mode = WICBitmapInterpolationModeHighQualityCubic;
                scaler.Initialize(&source, width, height, mode)?;
                scaler.cast()?
            };
        }
        if scale_premultiplied && !premultiplied {
            // SAFETY: as above.
            source = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &source) }?;
        }
        if self.turn != Turn::NONE {
            // A decoder reads top to bottom; a turn asks for the rows in
            // another order. Holding the pixels in memory keeps that from
            // decoding the file over and over.
            // SAFETY: plain calls on objects we own.
            source = unsafe {
                let held = self
                    .factory
                    .CreateBitmapFromSource(&source, WICBitmapCacheOnLoad)?;
                let rotator = self.factory.CreateBitmapFlipRotator()?;
                rotator.Initialize(&held, transform(self.turn))?;
                rotator.cast()?
            };
        }
        Ok(source)
    }
}

fn transform(turn: Turn) -> WICBitmapTransformOptions {
    let rotation = match turn.quarters % 4 {
        1 => WICBitmapTransformRotate90,
        2 => WICBitmapTransformRotate180,
        3 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    };
    if turn.mirror {
        WICBitmapTransformOptions(rotation.0 | WICBitmapTransformFlipHorizontal.0)
    } else {
        rotation
    }
}
