//! What sort of thing a kept file is, told from its name alone.
//!
//! The shelf never opens a file, so the extension is all there is to go
//! on. The kind picks the glyph a file shows while it has no thumbnail.

/// The sort of thing a kept file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Folder,
    Image,
    Video,
    Audio,
    Pdf,
    /// Text with a layout, such as a Word file.
    Document,
    Spreadsheet,
    Presentation,
    Archive,
    /// Plain text, code included.
    Text,
    Other,
}

const IMAGE: &[&str] = &[
    "avif", "bmp", "gif", "heic", "heif", "ico", "jpeg", "jpg", "png", "svg", "tif", "tiff", "webp",
];
const VIDEO: &[&str] = &[
    "avi", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "webm", "wmv",
];
const AUDIO: &[&str] = &["aac", "flac", "m4a", "mp3", "ogg", "opus", "wav", "wma"];
const PDF: &[&str] = &["pdf"];
const DOCUMENT: &[&str] = &["doc", "docx", "odt", "rtf"];
const SPREADSHEET: &[&str] = &["csv", "ods", "xls", "xlsx"];
const PRESENTATION: &[&str] = &["odp", "ppt", "pptx"];
const ARCHIVE: &[&str] = &["7z", "gz", "rar", "tar", "zip"];
const TEXT: &[&str] = &[
    "c", "cpp", "cs", "css", "h", "htm", "html", "ini", "js", "json", "log", "md", "ps1", "py",
    "rs", "toml", "ts", "txt", "xml", "yaml", "yml",
];

impl Kind {
    /// The kind of the file called `name`. A folder is a folder whatever
    /// its name ends in.
    pub fn of(name: &str, folder: bool) -> Self {
        if folder {
            return Self::Folder;
        }
        let Some(extension) = extension(name) else {
            return Self::Other;
        };
        let groups = [
            (IMAGE, Self::Image),
            (VIDEO, Self::Video),
            (AUDIO, Self::Audio),
            (PDF, Self::Pdf),
            (DOCUMENT, Self::Document),
            (SPREADSHEET, Self::Spreadsheet),
            (PRESENTATION, Self::Presentation),
            (ARCHIVE, Self::Archive),
            (TEXT, Self::Text),
        ];
        groups
            .iter()
            .find(|(names, _)| names.contains(&extension.as_str()))
            .map_or(Self::Other, |(_, kind)| *kind)
    }
}

/// What follows the last dot, in lower case. A name that starts with its
/// only dot, such as `.gitignore`, has no extension.
fn extension(name: &str) -> Option<String> {
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty()).then(|| extension.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_decides() {
        let cases = [
            ("holiday.jpg", Kind::Image),
            ("clip.mp4", Kind::Video),
            ("song.flac", Kind::Audio),
            ("invoice.pdf", Kind::Pdf),
            ("letter.docx", Kind::Document),
            ("budget.xlsx", Kind::Spreadsheet),
            ("pitch.pptx", Kind::Presentation),
            ("backup.zip", Kind::Archive),
            ("notes.txt", Kind::Text),
            ("main.rs", Kind::Text),
            ("setup.exe", Kind::Other),
        ];
        for (name, kind) in cases {
            assert_eq!(Kind::of(name, false), kind, "{name}");
        }
    }

    #[test]
    fn capitals_make_no_difference() {
        assert_eq!(Kind::of("HOLIDAY.JPG", false), Kind::Image);
        assert_eq!(Kind::of("Invoice.Pdf", false), Kind::Pdf);
    }

    #[test]
    fn only_the_last_extension_counts() {
        assert_eq!(Kind::of("archive.tar.gz", false), Kind::Archive);
        assert_eq!(Kind::of("photo.jpg.exe", false), Kind::Other);
    }

    #[test]
    fn names_without_an_extension_are_other() {
        for name in ["README", ".gitignore", "trailing.", "", "."] {
            assert_eq!(Kind::of(name, false), Kind::Other, "{name:?}");
        }
    }

    #[test]
    fn a_folder_is_a_folder_whatever_its_name() {
        assert_eq!(Kind::of("photos.zip", true), Kind::Folder);
        assert_eq!(Kind::of("New folder", true), Kind::Folder);
    }

    #[test]
    fn no_extension_is_listed_twice() {
        let all = [
            IMAGE,
            VIDEO,
            AUDIO,
            PDF,
            DOCUMENT,
            SPREADSHEET,
            PRESENTATION,
            ARCHIVE,
            TEXT,
        ];
        let mut seen: Vec<&str> = all.iter().flat_map(|group| group.iter().copied()).collect();
        let total = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), total);
        assert!(seen.iter().all(|name| *name == name.to_lowercase()));
    }
}
