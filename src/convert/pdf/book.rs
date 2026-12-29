//! A PDF whose pages each show one JPEG, edge to edge.

use std::io::{self, ErrorKind, Write};

use super::jpeg::Frame;
use super::object::{Dict, Object};
use super::writer::Writer;
use crate::theme::convert::{
    PDF_PAGE_MAX, PDF_PAGE_MIN, PDF_POINTS_PER_INCH, PICTURE_DPI, PICTURE_DPI_MAX, PICTURE_DPI_MIN,
};

/// The size of the page for a picture, in points: as large as the
/// picture is on paper, within what a page may be.
pub fn page_size(pixels: (u32, u32), dpi: (f64, f64)) -> (f64, f64) {
    let side = |pixels: u32, dpi: f64| {
        let sound = (PICTURE_DPI_MIN..=PICTURE_DPI_MAX).contains(&dpi);
        f64::from(pixels) * PDF_POINTS_PER_INCH / if sound { dpi } else { PICTURE_DPI }
    };
    let (width, height) = (side(pixels.0, dpi.0), side(pixels.1, dpi.1));
    // Too large a page shrinks as a whole and keeps its shape.
    let scale = (PDF_PAGE_MAX / width.max(height)).min(1.0);
    (
        (width * scale).max(PDF_PAGE_MIN),
        (height * scale).max(PDF_PAGE_MIN),
    )
}

/// How many colour components a colour profile describes.
fn profile_components(profile: &[u8]) -> Option<u8> {
    match profile.get(16..20)? {
        b"GRAY" => Some(1),
        b"RGB " => Some(3),
        _ => None,
    }
}

fn number(value: f64) -> Object {
    Object::Real(format!("{value:.2}"))
}

fn dict(entries: Vec<(&str, Object)>) -> Dict {
    let mut dict = Dict::default();
    for (key, value) in entries {
        dict.set(key.as_bytes(), value);
    }
    dict
}

pub struct Book<W: Write> {
    writer: Writer<W>,
    catalog: u32,
    group: u32,
    pages: Vec<u32>,
    /// The colour profiles written so far, each with its object number.
    profiles: Vec<(Vec<u8>, u32)>,
}

impl<W: Write> Book<W> {
    pub fn new(out: W) -> io::Result<Self> {
        let mut writer = Writer::new(out)?;
        let (catalog, group) = (writer.reserve(), writer.reserve());
        Ok(Self {
            writer,
            catalog,
            group,
            pages: Vec::new(),
            profiles: Vec::new(),
        })
    }

    /// Adds a page of this size, in points, that shows the JPEG.
    pub fn page(
        &mut self,
        jpeg: &[u8],
        frame: Frame,
        size: (f64, f64),
        profile: Option<&[u8]>,
    ) -> io::Result<()> {
        let colours = match (self.profile(profile, frame.components)?, frame.components) {
            (Some(profile), _) => {
                Object::Array(vec![Object::name("ICCBased"), Object::Reference(profile)])
            }
            (None, 1) => Object::name("DeviceGray"),
            (None, 3) => Object::name("DeviceRGB"),
            _ => return Err(ErrorKind::InvalidInput.into()),
        };
        let image = self.writer.reserve();
        let facts = dict(vec![
            ("Type", Object::name("XObject")),
            ("Subtype", Object::name("Image")),
            ("Width", Object::Integer(i64::from(frame.width))),
            ("Height", Object::Integer(i64::from(frame.height))),
            ("ColorSpace", colours),
            ("BitsPerComponent", Object::Integer(8)),
            ("Filter", Object::name("DCTDecode")),
        ]);
        self.writer.stream(image, &facts, jpeg)?;

        // A picture is one unit wide and high until it is stretched
        // over the page.
        let contents = self.writer.reserve();
        let drawing = format!("q {:.2} 0 0 {:.2} 0 0 cm /Im0 Do Q", size.0, size.1);
        self.writer
            .stream(contents, &Dict::default(), drawing.as_bytes())?;

        let page = self.writer.reserve();
        let pictures = dict(vec![("Im0", Object::Reference(image))]);
        let resources = dict(vec![("XObject", Object::Dict(pictures))]);
        let corners = vec![
            Object::Integer(0),
            Object::Integer(0),
            number(size.0),
            number(size.1),
        ];
        let facts = dict(vec![
            ("Type", Object::name("Page")),
            ("Parent", Object::Reference(self.group)),
            ("MediaBox", Object::Array(corners)),
            ("Resources", Object::Dict(resources)),
            ("Contents", Object::Reference(contents)),
        ]);
        self.writer.object(page, &Object::Dict(facts))?;
        self.pages.push(page);
        Ok(())
    }

    /// The object that holds this colour profile, written once however
    /// many pictures share it. `None` for a profile that does not fit
    /// the picture.
    fn profile(&mut self, profile: Option<&[u8]>, components: u8) -> io::Result<Option<u32>> {
        let Some(profile) = profile.filter(|&bytes| profile_components(bytes) == Some(components))
        else {
            return Ok(None);
        };
        if let Some((_, number)) = self.profiles.iter().find(|(known, _)| known == profile) {
            return Ok(Some(*number));
        }
        let number = self.writer.reserve();
        let fallback = if components == 1 {
            "DeviceGray"
        } else {
            "DeviceRGB"
        };
        let facts = dict(vec![
            ("N", Object::Integer(i64::from(components))),
            ("Alternate", Object::name(fallback)),
        ]);
        self.writer.stream(number, &facts, profile)?;
        self.profiles.push((profile.to_vec(), number));
        Ok(Some(number))
    }

    pub fn finish(self) -> io::Result<()> {
        self.writer.finish(self.catalog, self.group, &self.pages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::pdf::document::Document;
    use crate::convert::pdf::jpeg;
    use crate::convert::pdf::pages;

    #[test]
    fn a_page_is_as_large_as_the_picture_is_on_paper() {
        assert_eq!(page_size((600, 300), (300.0, 300.0)), (144.0, 72.0));
        assert_eq!(page_size((96, 192), (96.0, 96.0)), (72.0, 144.0));
        // Different across and down, as a fax has it.
        assert_eq!(page_size((200, 100), (200.0, 100.0)), (72.0, 72.0));
        // No sound resolution: that of a screen.
        for dpi in [0.0, -1.0, 1.0, 1e9, f64::NAN, f64::INFINITY] {
            assert_eq!(page_size((960, 480), (dpi, dpi)), (720.0, 360.0), "{dpi}");
        }
    }

    #[test]
    fn a_page_stays_within_what_a_pdf_allows() {
        let (width, height) = page_size((40_000, 20_000), (72.0, 72.0));
        assert!((width - PDF_PAGE_MAX).abs() < 0.001 && width <= PDF_PAGE_MAX);
        assert!((height - PDF_PAGE_MAX / 2.0).abs() < 0.001);
        let (width, height) = page_size((1, 100), (96.0, 96.0));
        assert_eq!((width, height), (PDF_PAGE_MIN, 75.0));
    }

    fn profile(space: &[u8; 4], filler: u8) -> Vec<u8> {
        let mut bytes = vec![filler; 128];
        bytes[16..20].copy_from_slice(space);
        bytes
    }

    /// What a page shows: the facts and bytes of its picture, and the
    /// page itself.
    fn shown(document: &Document, page: u32) -> (Dict, Vec<u8>, Dict) {
        let Object::Dict(page) = document.load(page).unwrap() else {
            panic!("a page that is no table");
        };
        let resources = page.get("Resources").unwrap().as_dict().unwrap();
        let pictures = resources.get("XObject").unwrap().as_dict().unwrap();
        let picture = document.resolve(pictures.get("Im0").unwrap()).unwrap();
        let Object::Stream(facts, bytes) = picture else {
            panic!("a picture that is no stream");
        };
        (facts, document.bytes(bytes).to_vec(), page)
    }

    /// The colours of a picture in a few words.
    fn colours(document: &Document, facts: &Dict) -> String {
        match facts.get("ColorSpace").unwrap() {
            Object::Name(name) => String::from_utf8_lossy(name).into_owned(),
            Object::Array(parts) => {
                assert!(parts[0].is_name("ICCBased"));
                let Object::Stream(facts, bytes) = document.resolve(&parts[1]).unwrap() else {
                    panic!("a profile that is no stream");
                };
                let filler = document.bytes(bytes)[0];
                format!("profile {filler} {:?}", facts.get("N").unwrap())
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_picture_gets_a_page_that_shows_it() {
        let colour = jpeg::tests::header(0xC0, 8, 640, 480, 3);
        let grey = jpeg::tests::header(0xC0, 8, 100, 200, 1);
        let frame = |bytes: &[u8]| jpeg::frame(bytes).unwrap();
        let mut file = Vec::new();
        let mut book = Book::new(&mut file).unwrap();
        book.page(&colour, frame(&colour), (480.0, 360.0), None)
            .unwrap();
        book.page(&grey, frame(&grey), (75.5, 151.0), None).unwrap();
        book.finish().unwrap();

        let document = Document::new(file).unwrap();
        let found = pages::read(&document).unwrap();
        assert_eq!(found.pages.len(), 2);
        let (facts, bytes, _) = shown(&document, found.pages[0].number);
        assert!(bytes == colour);
        assert!(facts.get("Filter").unwrap().is_name("DCTDecode"));
        assert_eq!(facts.get("Width"), Some(&Object::Integer(640)));
        assert_eq!(facts.get("Height"), Some(&Object::Integer(480)));
        assert_eq!(colours(&document, &facts), "DeviceRGB");

        let (facts, bytes, page) = shown(&document, found.pages[1].number);
        assert!(bytes == grey);
        assert_eq!(facts.get("Width"), Some(&Object::Integer(100)));
        assert_eq!(colours(&document, &facts), "DeviceGray");
        let mut size = Vec::new();
        crate::convert::pdf::writer::write(page.get("MediaBox").unwrap(), &mut size);
        assert_eq!(size, b"[0 0 75.50 151.00]");
        let drawing = document.resolve(page.get("Contents").unwrap()).unwrap();
        let Object::Stream(_, drawing) = drawing else {
            panic!("contents that are no stream");
        };
        assert_eq!(
            document.bytes(drawing),
            b"q 75.50 0 0 151.00 0 0 cm /Im0 Do Q"
        );
    }

    #[test]
    fn a_colour_profile_is_written_once_and_only_where_it_fits() {
        let colour = jpeg::tests::header(0xC0, 8, 640, 480, 3);
        let grey = jpeg::tests::header(0xC0, 8, 100, 200, 1);
        let (rgb, other_rgb, gray) = (
            profile(b"RGB ", 1),
            profile(b"RGB ", 2),
            profile(b"GRAY", 3),
        );
        let frame = |bytes: &[u8]| jpeg::frame(bytes).unwrap();
        let size = (10.0, 10.0);
        let mut file = Vec::new();
        let mut book = Book::new(&mut file).unwrap();
        book.page(&colour, frame(&colour), size, Some(&rgb))
            .unwrap();
        book.page(&colour, frame(&colour), size, Some(&rgb))
            .unwrap();
        book.page(&colour, frame(&colour), size, Some(&other_rgb))
            .unwrap();
        // A profile for another kind of picture is left out, and so is
        // one that is too short to be a profile.
        book.page(&colour, frame(&colour), size, Some(&gray))
            .unwrap();
        book.page(&grey, frame(&grey), size, Some(&gray)).unwrap();
        book.page(&grey, frame(&grey), size, Some(b"short"))
            .unwrap();
        book.finish().unwrap();

        let document = Document::new(file.clone()).unwrap();
        let found = pages::read(&document).unwrap();
        let seen: Vec<String> = found
            .pages
            .iter()
            .map(|page| colours(&document, &shown(&document, page.number).0))
            .collect();
        let expected = [
            "profile 1 Integer(3)",
            "profile 1 Integer(3)",
            "profile 2 Integer(3)",
            "DeviceRGB",
            "profile 3 Integer(1)",
            "DeviceGray",
        ];
        assert_eq!(seen, expected);
        // Two pictures share the first profile: three were written.
        let written = file.windows(10).filter(|bytes| bytes == b"/Alternate");
        assert_eq!(written.count(), 3);
    }

    #[test]
    fn a_picture_with_four_inks_is_not_taken() {
        let mut book = Book::new(Vec::new()).unwrap();
        let frame = Frame {
            width: 1,
            height: 1,
            components: 4,
        };
        assert!(book.page(b"", frame, (10.0, 10.0), None).is_err());
    }
}
