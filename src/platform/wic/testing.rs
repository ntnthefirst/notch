//! Test pictures, written and read back with the imaging component
//! directly, so a mistake in the code under test cannot hide itself.

use std::path::{Path, PathBuf};
use std::ptr::null;

use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICBitmapFrameDecode,
    IWICImagingFactory, WICBitmapEncoderNoCache, WICColorContextProfile, WICConvertBitmapSource,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{GUID, HSTRING, PROPVARIANT, w};

use super::Container;
use crate::platform::com::{Apartment, Threading};
use crate::platform::folders;

/// A picture to write for a test.
pub struct Sample<'a> {
    pub container: Container,
    pub size: (u32, u32),
    /// Blue, green, red and alpha for every pixel, row by row.
    pub bgra: &'a [u8],
    /// The pixel format of the file; the encoder's choice when `None`.
    pub format: Option<GUID>,
    /// The orientation tag, for JPEG and TIFF.
    pub tag: Option<u16>,
    pub profile: bool,
    pub dpi: Option<f64>,
}

impl<'a> Sample<'a> {
    pub fn new(container: Container, size: (u32, u32), bgra: &'a [u8]) -> Self {
        assert_eq!(bgra.len(), (size.0 * size.1 * 4) as usize);
        Self {
            container,
            size,
            bgra,
            format: None,
            tag: None,
            profile: false,
            dpi: None,
        }
    }
}

/// A picture file as an independent reader sees it.
pub struct Seen {
    pub size: (u32, u32),
    /// The stored pixels, not turned, as blue, green, red and alpha.
    pub bgra: Vec<u8>,
    pub container: GUID,
    pub format: GUID,
    pub tag: Option<u16>,
    pub profile: Option<Vec<u8>>,
    pub dpi: (f64, f64),
}

impl Seen {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * self.size.0 + x) * 4) as usize;
        [
            self.bgra[at],
            self.bgra[at + 1],
            self.bgra[at + 2],
            self.bgra[at + 3],
        ]
    }
}

/// The sRGB profile that ships with Windows, as a real profile to embed.
pub fn profile_path() -> PathBuf {
    let path = folders::system()
        .unwrap()
        .join(r"spool\drivers\color\sRGB Color Space Profile.icm");
    assert!(path.is_file(), "{}", path.display());
    path
}

fn factory() -> IWICImagingFactory {
    // SAFETY: creating a COM object; the caller holds an apartment.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.unwrap()
}

pub fn write(path: &Path, sample: &Sample) {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let factory = factory();
    let (width, height) = sample.size;
    // SAFETY: every pointer handed over is valid for its call, the pixel
    // buffer holds width * height * 4 bytes, and all objects are ours.
    unsafe {
        let stride = width * 4;
        let layout = GUID_WICPixelFormat32bppBGRA;
        let bitmap = factory
            .CreateBitmapFromMemory(width, height, &layout, stride, sample.bgra)
            .unwrap();
        let stream = factory.CreateStream().unwrap();
        let name = HSTRING::from(path.as_os_str());
        stream
            .InitializeFromFilename(&name, GENERIC_WRITE.0)
            .unwrap();
        let encoder = factory
            .CreateEncoder(&sample.container.guid(), null())
            .unwrap();
        encoder
            .Initialize(&stream, WICBitmapEncoderNoCache)
            .unwrap();
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options).unwrap();
        let frame = frame.unwrap();
        frame.Initialize(options.as_ref()).unwrap();
        frame.SetSize(width, height).unwrap();
        if let Some(dpi) = sample.dpi {
            frame.SetResolution(dpi, dpi).unwrap();
        }
        // The encoder may answer with the nearest format it can write.
        let mut format = sample.format.unwrap_or(layout);
        frame.SetPixelFormat(&mut format).unwrap();
        if let Some(wanted) = sample.format {
            assert_eq!(format, wanted, "the encoder cannot write this format");
        }
        if let Some(tag) = sample.tag {
            let writer = frame.GetMetadataQueryWriter().unwrap();
            let name = w!("System.Photo.Orientation");
            writer
                .SetMetadataByName(name, &PROPVARIANT::from(tag))
                .unwrap();
        }
        if sample.profile {
            let context = factory.CreateColorContext().unwrap();
            let profile = HSTRING::from(profile_path().as_os_str());
            context.InitializeFromFilename(&profile).unwrap();
            frame.SetColorContexts(&[Some(context)]).unwrap();
        }
        let converted = WICConvertBitmapSource(&format, &bitmap).unwrap();
        frame.WriteSource(&converted, null()).unwrap();
        frame.Commit().unwrap();
        encoder.Commit().unwrap();
    }
}

pub fn read(path: &Path) -> Seen {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let factory = factory();
    // SAFETY: every pointer handed over is valid for its call, the pixel
    // buffer holds width * height * 4 bytes, and all objects are ours.
    unsafe {
        let name = HSTRING::from(path.as_os_str());
        let options = WICDecodeMetadataCacheOnDemand;
        let decoder = factory
            .CreateDecoderFromFilename(&name, None, GENERIC_READ, options)
            .unwrap();
        let frame = decoder.GetFrame(0).unwrap();
        let (mut size, mut dpi) = ((0, 0), (0.0, 0.0));
        frame.GetSize(&mut size.0, &mut size.1).unwrap();
        frame.GetResolution(&mut dpi.0, &mut dpi.1).unwrap();
        let layout = GUID_WICPixelFormat32bppBGRA;
        let converted = WICConvertBitmapSource(&layout, &frame).unwrap();
        let mut bgra = vec![0_u8; (size.0 * size.1 * 4) as usize];
        converted.CopyPixels(null(), size.0 * 4, &mut bgra).unwrap();
        Seen {
            size,
            bgra,
            container: decoder.GetContainerFormat().unwrap(),
            format: frame.GetPixelFormat().unwrap(),
            tag: tag_of(&frame),
            profile: profile_of(&factory, &frame),
            dpi,
        }
    }
}

fn tag_of(frame: &IWICBitmapFrameDecode) -> Option<u16> {
    let mut tag = PROPVARIANT::default();
    // SAFETY: the name is a constant string and `tag` a valid empty value.
    unsafe {
        let reader = frame.GetMetadataQueryReader().ok()?;
        let name = w!("System.Photo.Orientation");
        reader.GetMetadataByName(name, &mut tag).ok()?;
    }
    u16::try_from(&tag).ok()
}

fn profile_of(factory: &IWICImagingFactory, frame: &IWICBitmapFrameDecode) -> Option<Vec<u8>> {
    // SAFETY: the slices and counters are valid for their calls.
    unsafe {
        // The calls without room only count; whether they also complain
        // about the missing room differs per codec.
        let mut count = 0;
        let _ = frame.GetColorContexts(&mut [], &mut count);
        let mut contexts: Vec<_> = (0..count)
            .map(|_| Some(factory.CreateColorContext().unwrap()))
            .collect();
        frame.GetColorContexts(&mut contexts, &mut count).ok()?;
        let context = contexts.into_iter().flatten().next()?;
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
