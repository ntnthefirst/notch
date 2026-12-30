//! One thing that was copied.
//!
//! Items exist in memory only. Nothing here can be written to disk, and
//! `Debug` shows what an item is and how large, never what it holds.

use std::borrow::Cow;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::classify;

/// Between the names of several copied files in one label.
const NAME_SEPARATOR: &str = ", ";

/// Names an item for as long as its history lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ItemId(pub(super) u64);

impl ItemId {
    /// The number, to name the element of a list that shows the item.
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// What an item is. Decides its icon, its filter and its suggestion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Link,
    Code,
    Colour,
    Calculation,
    DateTime,
    Address,
    Image,
    Files,
}

impl Kind {
    pub const ALL: [Self; 9] = [
        Self::Text,
        Self::Link,
        Self::Code,
        Self::Colour,
        Self::Calculation,
        Self::DateTime,
        Self::Address,
        Self::Image,
        Self::Files,
    ];
}

/// Names pixel data that somebody else owns. The history hands it back
/// when the item leaves, so the owner can free the pixels. Two captures of
/// the same picture should carry the same handle: that is how the history
/// knows them as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PixelHandle(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: PixelHandle,
    /// How much memory the owner keeps for the picture, for the size
    /// limit of the history.
    pub byte_len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RichFormat {
    Html,
    Rtf,
}

/// A formatted rendering of a text, as the bytes the clipboard held.
/// Never read here, only handed back for a paste.
#[derive(Clone, PartialEq, Eq)]
pub struct RichText {
    pub format: RichFormat,
    pub data: Vec<u8>,
}

/// A copied text and the formatted renderings that came with it.
#[derive(Clone, PartialEq, Eq)]
pub struct CopiedText {
    pub plain: String,
    pub rich: Vec<RichText>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Content {
    Text(CopiedText),
    Image(Image),
    Files(Vec<PathBuf>),
}

impl Content {
    /// A text without formatting.
    pub fn text(plain: impl Into<String>) -> Self {
        Self::Text(CopiedText {
            plain: plain.into(),
            rich: Vec::new(),
        })
    }

    /// How much this content counts towards the size limit of the history.
    pub fn byte_size(&self) -> usize {
        match self {
            Self::Text(text) => {
                text.plain.len() + text.rich.iter().map(|rich| rich.data.len()).sum::<usize>()
            }
            Self::Image(image) => image.byte_len,
            Self::Files(paths) => paths.iter().map(|path| path.as_os_str().len()).sum(),
        }
    }

    /// Content with nothing to show or paste.
    pub fn is_blank(&self) -> bool {
        match self {
            Self::Text(text) => text.plain.trim().is_empty(),
            Self::Image(image) => image.width == 0 || image.height == 0,
            Self::Files(paths) => paths.is_empty(),
        }
    }

    /// Whether this is the same thing copied again. Formatting does not
    /// count: the same words from another program are the same words.
    pub fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a.plain == b.plain,
            (Self::Image(a), Self::Image(b)) => a.pixels == b.pixels,
            (Self::Files(a), Self::Files(b)) => a == b,
            _ => false,
        }
    }

    fn kind(&self) -> Kind {
        match self {
            Self::Text(text) => classify::classify(&text.plain),
            Self::Image(_) => Kind::Image,
            Self::Files(_) => Kind::Files,
        }
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} bytes)", text.plain.len()),
            Self::Image(image) => write!(f, "Image({}x{})", image.width, image.height),
            Self::Files(paths) => write!(f, "Files({})", paths.len()),
        }
    }
}

/// What the listener hands over for one clipboard change.
#[derive(Clone, PartialEq, Eq)]
pub struct Capture {
    pub content: Content,
    pub copied_at: SystemTime,
    /// The program the content was copied from, when Windows tells.
    pub source_app: Option<String>,
}

impl fmt::Debug for Capture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Capture({:?})", self.content)
    }
}

/// One entry of the history.
#[derive(Clone, PartialEq, Eq)]
pub struct Item {
    id: ItemId,
    content: Content,
    kind: Kind,
    copied_at: SystemTime,
    source_app: Option<String>,
    pinned: bool,
}

impl Item {
    pub(super) fn new(id: ItemId, capture: Capture) -> Self {
        Self {
            id,
            kind: capture.content.kind(),
            content: capture.content,
            copied_at: capture.copied_at,
            source_app: capture.source_app,
            pinned: false,
        }
    }

    /// Takes over a newer capture of the same content: its time, its
    /// source and its formatting. The item keeps its name and its pin.
    pub(super) fn refresh(&mut self, capture: Capture) {
        self.content = capture.content;
        self.copied_at = capture.copied_at;
        self.source_app = capture.source_app;
    }

    pub(super) fn set_pinned(&mut self, pinned: bool) {
        self.pinned = pinned;
    }

    pub fn id(&self) -> ItemId {
        self.id
    }

    pub fn content(&self) -> &Content {
        &self.content
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn copied_at(&self) -> SystemTime {
        self.copied_at
    }

    pub fn source_app(&self) -> Option<&str> {
        self.source_app.as_deref()
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned
    }

    pub fn byte_size(&self) -> usize {
        self.content.byte_size()
    }

    /// The plain text of a text item.
    pub fn text(&self) -> Option<&str> {
        match &self.content {
            Content::Text(text) => Some(&text.plain),
            _ => None,
        }
    }

    /// The words that stand for this item in the list, and that a search
    /// looks through: the text itself, or the names of the files. A
    /// picture has none.
    pub fn label(&self) -> Cow<'_, str> {
        match &self.content {
            Content::Text(text) => Cow::Borrowed(&text.plain),
            Content::Image(_) => Cow::Borrowed(""),
            Content::Files(paths) => {
                let names: Vec<Cow<'_, str>> = paths.iter().map(|path| file_name(path)).collect();
                Cow::Owned(names.join(NAME_SEPARATOR))
            }
        }
    }
}

impl fmt::Debug for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Item")
            .field("id", &self.id.0)
            .field("kind", &self.kind)
            .field("content", &self.content)
            .field("pinned", &self.pinned)
            .finish()
    }
}

/// The last part of a path, or all of it for a drive or a share.
fn file_name(path: &Path) -> Cow<'_, str> {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
}

#[cfg(test)]
mod tests;
