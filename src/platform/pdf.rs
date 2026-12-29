//! Drawing the pages of a PDF, through the reader that comes with
//! Windows (`Windows.Data.Pdf`). Nothing is shown: pages are drawn into
//! memory.
//!
//! Every call here waits for Windows to finish, so the calling thread
//! must be in a multithreaded apartment; in any other, waiting would
//! hang.

use std::path::{self, Path};

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::Foundation::{E_FAIL, ERROR_WRONG_PASSWORD};
use windows::Win32::Graphics::Imaging::{CLSID_WICJpegEncoder, CLSID_WICPngEncoder};
use windows::core::{Error, HRESULT, HSTRING, Result};

/// Why a PDF did not open.
#[derive(Debug)]
pub enum Failure {
    /// It asks for a password.
    Locked,
    Windows(Error),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        if error.code() == HRESULT::from_win32(ERROR_WRONG_PASSWORD.0) {
            Self::Locked
        } else {
            Self::Windows(error)
        }
    }
}

/// The kind of picture a page is drawn into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawing {
    Png,
    Jpeg,
}

/// An open PDF.
pub struct Pdf {
    document: PdfDocument,
    /// How many pixels Windows draws for each pixel it is asked for.
    stretch: f64,
}

impl Pdf {
    pub fn open(path: &Path) -> std::result::Result<Self, Failure> {
        // Windows takes a full path only.
        let path = path::absolute(path).map_err(Error::from)?;
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
        let document = PdfDocument::LoadFromFileAsync(&file)?.get()?;
        let stretch = stretch(&document);
        Ok(Self { document, stretch })
    }

    pub fn page_count(&self) -> Result<u32> {
        self.document.PageCount()
    }

    /// Width and height of a page as it is shown, turned the way the
    /// file says, in units of 1/96 inch. Pages count from zero.
    pub fn page_size(&self, index: u32) -> Result<(f64, f64)> {
        let size = self.document.GetPage(index)?.Size()?;
        Ok((f64::from(size.Width), f64::from(size.Height)))
    }

    /// Draws a page on white at about this many pixels, and returns the
    /// bytes of the picture file. The picture can come out a pixel or
    /// two larger or smaller than asked.
    pub fn draw(&self, index: u32, pixels: (u32, u32), drawing: Drawing) -> Result<Vec<u8>> {
        let ask = |pixels: u32| ((f64::from(pixels) / self.stretch).round() as u32).max(1);
        draw(
            &self.document,
            index,
            (ask(pixels.0), Some(ask(pixels.1))),
            drawing,
        )
    }
}

/// Windows multiplies the size it is asked for by the scale of the
/// screen, which a picture in memory has nothing to do with. The factor
/// is measured by drawing the first page small.
fn stretch(document: &PdfDocument) -> f64 {
    const ASKED: u32 = 100;
    let drawn = draw(document, 0, (ASKED, None), Drawing::Png).unwrap_or_default();
    match png_width(&drawn) {
        Some(width) if width > 0 => f64::from(width) / f64::from(ASKED),
        _ => 1.0,
    }
}

/// The width a PNG file states in its first chunk.
fn png_width(bytes: &[u8]) -> Option<u32> {
    let is_png = bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.get(12..16)? == b"IHDR";
    let width = bytes.get(16..20)?.try_into().ok()?;
    is_png.then_some(u32::from_be_bytes(width))
}

/// Draws a page at the size asked for, as Windows understands it. With
/// no height the page keeps its shape.
fn draw(
    document: &PdfDocument,
    index: u32,
    (width, height): (u32, Option<u32>),
    drawing: Drawing,
) -> Result<Vec<u8>> {
    let page = document.GetPage(index)?;
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth(width)?;
    if let Some(height) = height {
        options.SetDestinationHeight(height)?;
    }
    // The encoders are named by the class of their WIC component.
    options.SetBitmapEncoderId(match drawing {
        Drawing::Png => CLSID_WICPngEncoder,
        Drawing::Jpeg => CLSID_WICJpegEncoder,
    })?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .get()?;

    let size = u32::try_from(stream.Size()?).map_err(|_| Error::from(E_FAIL))?;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.get()?;
    let mut bytes = vec![0_u8; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_width_of_a_png_is_read_from_its_first_chunk() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend([0, 0, 1, 44, 0, 0, 0, 200]);
        assert_eq!(png_width(&png), Some(300));
        assert_eq!(png_width(&png[..19]), None);
        assert_eq!(png_width(b"\xff\xd8\xff\xe0 a JPEG, not a PNG"), None);
        assert_eq!(png_width(b""), None);
    }
}
