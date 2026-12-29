//! What a paste of an item puts on the clipboard.
//!
//! The plan is data: the formats to offer, richest first, each with what
//! it holds. Writing them to the clipboard and sending the paste belong
//! to the Windows side.

use std::borrow::Cow;
use std::fmt;
use std::path::PathBuf;

use super::item::{Content, Image, Item, RichFormat};

/// Between the paths of several files that are pasted as text.
const LINE_BREAK: &str = "\r\n";

/// How an item is pasted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteMode {
    /// With everything that was copied: formatting, the picture, the files.
    Rich,
    /// As plain text only.
    PlainText,
}

impl PasteMode {
    /// Shift held while pasting asks for plain text.
    pub const fn from_shift(held: bool) -> Self {
        if held { Self::PlainText } else { Self::Rich }
    }
}

/// One format to offer on the clipboard.
#[derive(Clone, PartialEq, Eq)]
pub enum Offer<'a> {
    /// Plain text.
    Text(Cow<'a, str>),
    /// The bytes of the clipboard's HTML format, as they were captured.
    Html(&'a [u8]),
    /// The bytes of the clipboard's rich text format, as they were
    /// captured.
    Rtf(&'a [u8]),
    /// A picture, for the owner of its pixels to render.
    Image(Image),
    /// Files, as a file drop.
    Files(&'a [PathBuf]),
}

impl fmt::Debug for Offer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Html(data) => write!(f, "Html({} bytes)", data.len()),
            Self::Rtf(data) => write!(f, "Rtf({} bytes)", data.len()),
            Self::Image(image) => write!(f, "Image({}x{})", image.width, image.height),
            Self::Files(paths) => write!(f, "Files({})", paths.len()),
        }
    }
}

/// The formats a paste of this item offers, richest first.
///
/// As plain text, a text loses its formatting and files become their
/// paths, one on each line. A picture has no plain form and is pasted as
/// it is either way.
pub fn plan(item: &Item, mode: PasteMode) -> Vec<Offer<'_>> {
    match (item.content(), mode) {
        (Content::Text(text), PasteMode::Rich) => {
            let rich = text.rich.iter().map(|rich| match rich.format {
                RichFormat::Html => Offer::Html(&rich.data),
                RichFormat::Rtf => Offer::Rtf(&rich.data),
            });
            let plain = Offer::Text(Cow::Borrowed(&text.plain));
            rich.chain([plain]).collect()
        }
        (Content::Text(text), PasteMode::PlainText) => {
            vec![Offer::Text(Cow::Borrowed(&text.plain))]
        }
        (Content::Image(image), _) => vec![Offer::Image(*image)],
        (Content::Files(paths), PasteMode::Rich) => vec![Offer::Files(paths)],
        (Content::Files(paths), PasteMode::PlainText) => {
            let lines: Vec<Cow<'_, str>> =
                paths.iter().map(|path| path.to_string_lossy()).collect();
            vec![Offer::Text(Cow::Owned(lines.join(LINE_BREAK)))]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::item::{Capture, CopiedText, ItemId, PixelHandle, RichText};
    use std::time::SystemTime;

    fn item(content: Content) -> Item {
        let capture = Capture {
            content,
            copied_at: SystemTime::UNIX_EPOCH,
            source_app: None,
        };
        Item::new(ItemId(1), capture)
    }

    fn formatted() -> Item {
        item(Content::Text(CopiedText {
            plain: "vet".to_owned(),
            rich: vec![
                RichText {
                    format: RichFormat::Html,
                    data: b"<b>vet</b>".to_vec(),
                },
                RichText {
                    format: RichFormat::Rtf,
                    data: b"{\\rtf1 \\b vet}".to_vec(),
                },
            ],
        }))
    }

    fn picture() -> Image {
        Image {
            width: 640,
            height: 480,
            pixels: PixelHandle(9),
            byte_len: 1_000,
        }
    }

    fn files() -> Vec<PathBuf> {
        vec![
            PathBuf::from(r"C:\Users\jan\verslag.pdf"),
            PathBuf::from("D:\\foto's\\zomer \u{2600}.png"),
        ]
    }

    #[test]
    fn shift_asks_for_plain_text() {
        assert_eq!(PasteMode::from_shift(false), PasteMode::Rich);
        assert_eq!(PasteMode::from_shift(true), PasteMode::PlainText);
    }

    #[test]
    fn formatted_text_offers_its_formats_and_then_the_plain_text() {
        let item = formatted();
        assert_eq!(
            plan(&item, PasteMode::Rich),
            [
                Offer::Html(b"<b>vet</b>"),
                Offer::Rtf(b"{\\rtf1 \\b vet}"),
                Offer::Text(Cow::Borrowed("vet")),
            ]
        );
    }

    #[test]
    fn with_shift_only_the_plain_text_is_offered() {
        let item = formatted();
        assert_eq!(
            plan(&item, PasteMode::PlainText),
            [Offer::Text(Cow::Borrowed("vet"))]
        );
    }

    #[test]
    fn text_without_formatting_is_the_same_either_way() {
        let text = "  twee regels\r\n\tmet \u{1f600} en e\u{301}\n";
        let item = item(Content::text(text));
        let plain = [Offer::Text(Cow::Borrowed(text))];
        assert_eq!(plan(&item, PasteMode::Rich), plain);
        assert_eq!(plan(&item, PasteMode::PlainText), plain);
    }

    #[test]
    fn a_picture_is_pasted_as_a_picture_either_way() {
        let item = item(Content::Image(picture()));
        assert_eq!(plan(&item, PasteMode::Rich), [Offer::Image(picture())]);
        assert_eq!(plan(&item, PasteMode::PlainText), [Offer::Image(picture())]);
    }

    #[test]
    fn files_are_pasted_as_files_or_with_shift_as_their_paths() {
        let item = item(Content::Files(files()));
        assert_eq!(plan(&item, PasteMode::Rich), [Offer::Files(&files())]);
        let paths = "C:\\Users\\jan\\verslag.pdf\r\nD:\\foto's\\zomer \u{2600}.png";
        assert_eq!(
            plan(&item, PasteMode::PlainText),
            [Offer::Text(Cow::Borrowed(paths))]
        );
    }

    #[test]
    fn debug_output_never_shows_content() {
        let shown = format!(
            "{:?} {:?}",
            plan(&formatted(), PasteMode::Rich),
            plan(&item(Content::Files(files())), PasteMode::PlainText)
        );
        assert!(!shown.contains("vet") && !shown.contains("jan"), "{shown}");
        assert!(shown.contains("Html(10 bytes)"), "{shown}");
    }
}
