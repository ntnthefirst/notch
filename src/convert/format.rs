//! What a file holds, as far as conversions care: told from its extension
//! and, where they are known, from its first bytes.

/// A picture format that can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Bmp,
    Tiff,
    Gif,
}

impl ImageFormat {
    /// The extension a new file of this format gets, without the dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
            Self::Gif => "gif",
        }
    }
}

/// A picture format a page of a PDF can be saved in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageFormat {
    Jpeg,
    Png,
}

impl PageFormat {
    /// The extension a new file of this format gets, without the dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => ImageFormat::Jpeg.extension(),
            Self::Png => ImageFormat::Png.extension(),
        }
    }
}

/// What a file is to the converter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A picture Windows may be able to open, with its format when that
    /// is one that can be written too.
    Picture(Option<ImageFormat>),
    Pdf,
    /// Anything else, folders included. It can still go into a ZIP.
    Other,
}

/// How many of a file's first bytes [`Kind::of`] looks at.
pub const HEADER_BYTES: usize = 16;

impl Kind {
    /// The kind of a file with this extension (without the dot, `None`
    /// when it has none) that starts with these bytes. The bytes win:
    /// a JPEG that is called `.png` is still a JPEG.
    pub fn of(extension: Option<&str>, header: &[u8]) -> Self {
        from_header(header)
            .or_else(|| extension.map(from_extension))
            .unwrap_or(Self::Other)
    }
}

fn from_extension(extension: &str) -> Kind {
    const PICTURES: [&str; 13] = [
        "webp", "heic", "heif", "hif", "avif", "ico", "jxr", "wdp", "dds", "jxl", "dng", "jfif",
        "jpe",
    ];
    let extension = extension.to_ascii_lowercase();
    match extension.as_str() {
        "jpg" | "jpeg" => Kind::Picture(Some(ImageFormat::Jpeg)),
        "png" => Kind::Picture(Some(ImageFormat::Png)),
        "bmp" | "dib" => Kind::Picture(Some(ImageFormat::Bmp)),
        "tif" | "tiff" => Kind::Picture(Some(ImageFormat::Tiff)),
        "gif" => Kind::Picture(Some(ImageFormat::Gif)),
        "pdf" => Kind::Pdf,
        other if PICTURES.contains(&other) => Kind::Picture(None),
        _ => Kind::Other,
    }
}

fn from_header(header: &[u8]) -> Option<Kind> {
    let picture = |format| Some(Kind::Picture(Some(format)));
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        return picture(ImageFormat::Png);
    }
    if header.starts_with(b"\xff\xd8\xff") {
        return picture(ImageFormat::Jpeg);
    }
    if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        return picture(ImageFormat::Gif);
    }
    if header.starts_with(b"II*\0") || header.starts_with(b"MM\0*") {
        return picture(ImageFormat::Tiff);
    }
    // "BM" alone is too common a start; the four reserved bytes that
    // follow the file size are always zero in a bitmap.
    if header.starts_with(b"BM") && header.get(6..10) == Some(&[0; 4]) {
        return picture(ImageFormat::Bmp);
    }
    if header.starts_with(b"%PDF-") {
        return Some(Kind::Pdf);
    }
    if header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP") {
        return Some(Kind::Picture(None));
    }
    if header.get(4..8) == Some(b"ftyp") && is_picture_brand(header.get(8..12)?) {
        return Some(Kind::Picture(None));
    }
    None
}

/// Brands of HEIF and AVIF pictures. The same container also holds video.
fn is_picture_brand(brand: &[u8]) -> bool {
    const BRANDS: [&[u8]; 8] = [
        b"heic", b"heix", b"heim", b"heis", b"mif1", b"msf1", b"avif", b"avis",
    ];
    BRANDS.contains(&brand)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_BYTES: &[u8] = &[];

    #[test]
    fn extensions_are_read_without_regard_to_case() {
        let cases = [
            ("jpg", Kind::Picture(Some(ImageFormat::Jpeg))),
            ("JPEG", Kind::Picture(Some(ImageFormat::Jpeg))),
            ("Png", Kind::Picture(Some(ImageFormat::Png))),
            ("bmp", Kind::Picture(Some(ImageFormat::Bmp))),
            ("TIF", Kind::Picture(Some(ImageFormat::Tiff))),
            ("tiff", Kind::Picture(Some(ImageFormat::Tiff))),
            ("gif", Kind::Picture(Some(ImageFormat::Gif))),
            ("webp", Kind::Picture(None)),
            ("HEIC", Kind::Picture(None)),
            ("avif", Kind::Picture(None)),
            ("pdf", Kind::Pdf),
            ("PDF", Kind::Pdf),
            ("docx", Kind::Other),
            ("", Kind::Other),
        ];
        for (extension, expected) in cases {
            assert_eq!(Kind::of(Some(extension), NO_BYTES), expected, "{extension}");
        }
        assert_eq!(Kind::of(None, NO_BYTES), Kind::Other);
    }

    #[test]
    fn the_first_bytes_tell_what_a_file_is() {
        let cases: [(&[u8], Kind); 10] = [
            (
                b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR",
                Kind::Picture(Some(ImageFormat::Png)),
            ),
            (
                b"\xff\xd8\xff\xe0\0\x10JFIF",
                Kind::Picture(Some(ImageFormat::Jpeg)),
            ),
            (b"GIF89a\x01\0\x01\0", Kind::Picture(Some(ImageFormat::Gif))),
            (b"II*\0\x08\0\0\0", Kind::Picture(Some(ImageFormat::Tiff))),
            (b"MM\0*\0\0\0\x08", Kind::Picture(Some(ImageFormat::Tiff))),
            (
                b"BM\x46\0\0\0\0\0\0\0\x36\0\0\0",
                Kind::Picture(Some(ImageFormat::Bmp)),
            ),
            (b"RIFF\x24\0\0\0WEBPVP8 ", Kind::Picture(None)),
            (b"\0\0\0\x18ftypheic\0\0\0\0", Kind::Picture(None)),
            (b"\0\0\0\x1cftypavif\0\0\0\0", Kind::Picture(None)),
            (b"%PDF-1.7\n", Kind::Pdf),
        ];
        for (header, expected) in cases {
            assert_eq!(Kind::of(None, header), expected, "{header:?}");
        }
    }

    #[test]
    fn the_bytes_win_over_the_extension() {
        let jpeg = b"\xff\xd8\xff\xe1";
        assert_eq!(
            Kind::of(Some("png"), jpeg),
            Kind::Picture(Some(ImageFormat::Jpeg))
        );
        assert_eq!(Kind::of(Some("txt"), b"%PDF-1.4"), Kind::Pdf);
    }

    #[test]
    fn unknown_bytes_leave_it_to_the_extension() {
        assert_eq!(Kind::of(Some("pdf"), b"\n\n%PDF-1.4"), Kind::Pdf);
        assert_eq!(
            Kind::of(Some("jpg"), b"not a picture"),
            Kind::Picture(Some(ImageFormat::Jpeg))
        );
        assert_eq!(
            Kind::of(Some("txt"), b"BM is how this text starts"),
            Kind::Other
        );
        // Video in the same container as HEIC is not a picture.
        assert_eq!(
            Kind::of(Some("mp4"), b"\0\0\0\x18ftypmp42\0\0\0\0"),
            Kind::Other
        );
    }
}
