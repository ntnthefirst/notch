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

/// A sound format that can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioFormat {
    Mp3,
    M4a,
    Wav,
    Flac,
}

impl AudioFormat {
    /// The extension a new file of this format gets, without the dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Wav => "wav",
            Self::Flac => "flac",
        }
    }
}

/// A document of an office program, by the kind of program that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Document {
    /// Running text, as from Word or Writer.
    Text,
    /// A spreadsheet, as from Excel or Calc.
    Sheet,
    /// A slide show, as from PowerPoint or Impress.
    Slides,
}

/// What a file is to the converter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A picture Windows may be able to open, with its format when that
    /// is one that can be written too.
    Picture(Option<ImageFormat>),
    Pdf,
    /// Sound, with its format when that is one that can be written too.
    Audio(Option<AudioFormat>),
    Video,
    Document(Document),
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
        match (from_header(header), extension.map(from_extension)) {
            // The containers of video hold sound alone just as well, and
            // then only the name says so.
            (Some(Self::Video), Some(sound @ Self::Audio(_))) => sound,
            (Some(kind), _) | (None, Some(kind)) => kind,
            (None, None) => Self::Other,
        }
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
        "mp3" => Kind::Audio(Some(AudioFormat::Mp3)),
        "m4a" => Kind::Audio(Some(AudioFormat::M4a)),
        "wav" => Kind::Audio(Some(AudioFormat::Wav)),
        "flac" => Kind::Audio(Some(AudioFormat::Flac)),
        other if PICTURES.contains(&other) => Kind::Picture(None),
        other if SOUNDS.contains(&other) => Kind::Audio(None),
        other if VIDEOS.contains(&other) => Kind::Video,
        other if TEXTS.contains(&other) => Kind::Document(Document::Text),
        other if SHEETS.contains(&other) => Kind::Document(Document::Sheet),
        other if SLIDES.contains(&other) => Kind::Document(Document::Slides),
        _ => Kind::Other,
    }
}

/// Sound that Windows may be able to read but that is never written.
const SOUNDS: [&str; 10] = [
    "aac", "wma", "ogg", "oga", "opus", "mka", "aif", "aiff", "amr", "m4b",
];
// Without `ts`: far more files with that name hold program text than a
// broadcast recording.
const VIDEOS: [&str; 15] = [
    "mp4", "m4v", "mov", "avi", "wmv", "mkv", "webm", "3gp", "3g2", "mpg", "mpeg", "mts", "m2ts",
    "asf", "ogv",
];
const TEXTS: [&str; 7] = ["docx", "doc", "docm", "dotx", "dot", "rtf", "odt"];
const SHEETS: [&str; 5] = ["xlsx", "xls", "xlsm", "xlsb", "ods"];
const SLIDES: [&str; 7] = ["pptx", "ppt", "pptm", "ppsx", "pps", "ppsm", "odp"];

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
    if header.get(4..8) == Some(b"ftyp") {
        let brand = header.get(8..12)?;
        return Some(if is_picture_brand(brand) {
            Kind::Picture(None)
        } else if brand == b"M4A " || brand == b"M4B " {
            Kind::Audio(Some(AudioFormat::M4a))
        } else {
            Kind::Video
        });
    }
    from_media_header(header)
}

fn from_media_header(header: &[u8]) -> Option<Kind> {
    /// How a file of Windows Media starts, sound or video.
    const ASF: [u8; 8] = [0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11];
    /// How Matroska and WebM start.
    const EBML: [u8; 4] = [0x1a, 0x45, 0xdf, 0xa3];
    let riff = |form: &[u8; 4]| header.starts_with(b"RIFF") && header.get(8..12) == Some(form);
    if riff(b"WAVE") {
        return Some(Kind::Audio(Some(AudioFormat::Wav)));
    }
    if header.starts_with(b"fLaC") {
        return Some(Kind::Audio(Some(AudioFormat::Flac)));
    }
    // The tag in front of an MP3. One without a tag is told by its name.
    if header.starts_with(b"ID3") {
        return Some(Kind::Audio(Some(AudioFormat::Mp3)));
    }
    let video = riff(b"AVI ")
        || header.starts_with(&ASF)
        || header.starts_with(&EBML)
        || header.starts_with(b"OggS");
    video.then_some(Kind::Video)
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
            ("MP3", Kind::Audio(Some(AudioFormat::Mp3))),
            ("m4a", Kind::Audio(Some(AudioFormat::M4a))),
            ("wav", Kind::Audio(Some(AudioFormat::Wav))),
            ("flac", Kind::Audio(Some(AudioFormat::Flac))),
            ("ogg", Kind::Audio(None)),
            ("wma", Kind::Audio(None)),
            ("mp4", Kind::Video),
            ("MOV", Kind::Video),
            ("mkv", Kind::Video),
            ("docx", Kind::Document(Document::Text)),
            ("RTF", Kind::Document(Document::Text)),
            ("xlsx", Kind::Document(Document::Sheet)),
            ("ods", Kind::Document(Document::Sheet)),
            ("pptx", Kind::Document(Document::Slides)),
            ("pps", Kind::Document(Document::Slides)),
            ("txt", Kind::Other),
            ("md", Kind::Other),
            ("csv", Kind::Other),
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
        // An office document is a ZIP or an older container, like many
        // other files. Its name tells which program it is for.
        assert_eq!(
            Kind::of(Some("docx"), b"PK\x03\x04\x14\0\x06\0"),
            Kind::Document(Document::Text)
        );
        assert_eq!(
            Kind::of(Some("zip"), b"PK\x03\x04\x14\0\x06\0"),
            Kind::Other
        );
    }

    #[test]
    fn sound_and_video_are_told_from_their_first_bytes() {
        let cases: [(&[u8], Kind); 9] = [
            (
                b"RIFF\x24\x08\0\0WAVEfmt ",
                Kind::Audio(Some(AudioFormat::Wav)),
            ),
            (b"fLaC\0\0\0\x22", Kind::Audio(Some(AudioFormat::Flac))),
            (
                b"ID3\x04\0\0\0\0\0\x23",
                Kind::Audio(Some(AudioFormat::Mp3)),
            ),
            (
                b"\0\0\0\x1cftypM4A \0\0\0\0",
                Kind::Audio(Some(AudioFormat::M4a)),
            ),
            (b"\0\0\0\x18ftypmp42\0\0\0\0", Kind::Video),
            (b"\0\0\0\x14ftypqt  \0\0\0\0", Kind::Video),
            (b"RIFF\x24\x08\0\0AVI LIST", Kind::Video),
            (b"\x1a\x45\xdf\xa3\x9f\x42\x86\x81", Kind::Video),
            (b"\x30\x26\xb2\x75\x8e\x66\xcf\x11\xa6\xd9", Kind::Video),
        ];
        for (header, expected) in cases {
            assert_eq!(Kind::of(None, header), expected, "{header:?}");
        }
        // Video in the same container as HEIC is not a picture.
        assert_eq!(
            Kind::of(Some("heic"), b"\0\0\0\x18ftypmp42\0\0\0\0"),
            Kind::Video
        );
    }

    #[test]
    fn a_container_of_video_with_the_name_of_sound_is_sound() {
        let mp4 = b"\0\0\0\x18ftypmp42\0\0\0\0";
        assert_eq!(
            Kind::of(Some("m4a"), mp4),
            Kind::Audio(Some(AudioFormat::M4a))
        );
        assert_eq!(Kind::of(Some("mp4"), mp4), Kind::Video);
        assert_eq!(Kind::of(Some("ogg"), b"OggS\0\x02\0\0"), Kind::Audio(None));
        assert_eq!(Kind::of(Some("ogv"), b"OggS\0\x02\0\0"), Kind::Video);
        let asf = b"\x30\x26\xb2\x75\x8e\x66\xcf\x11";
        assert_eq!(Kind::of(Some("wma"), asf), Kind::Audio(None));
        // Sound that is certain from its bytes keeps its own format.
        assert_eq!(
            Kind::of(Some("mp3"), b"fLaC\0\0\0\x22"),
            Kind::Audio(Some(AudioFormat::Flac))
        );
    }
}
