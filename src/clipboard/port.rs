//! The clipboard of Windows, as the rest of the app sees it.
//!
//! There is one clipboard for the whole PC. Every desktop shares it, the
//! hidden test desktop included, so no test may ever touch the real one.
//! That is why everything that decides sits on this side of [`Port`],
//! where a scripted port can stand in for Windows, and why the port
//! behind it only fetches and carries.
//!
//! A port never chooses what is kept. It shows which formats a change
//! holds, and hands over what was copied only for a [`Permit`].

use std::fmt;
use std::path::PathBuf;

use super::item::CopiedText;
use super::privacy::{Permit, Signals};
use crate::strings::{Lang, Text};

#[cfg(any(test, feature = "dev"))]
pub mod fake;
#[cfg(test)]
mod guard;
mod system;

pub use system::SystemClipboard;

/// Why a look at the clipboard gave nothing. A copy that is not kept is
/// not the user's concern, so this is never shown. It never holds content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// Another program kept the clipboard open for as long as the app
    /// was willing to wait.
    Busy,
    /// More than the app reads.
    TooLarge,
    /// In a form the app does not understand, or damaged.
    Unreadable,
    /// Windows refused. Holds the code it gave.
    Failed(i32),
}

/// Why an item did not get back on the clipboard, or from there into a
/// window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteError {
    /// The item left the history in the meantime.
    ItemGone,
    /// Another program kept the clipboard open. The clipboard is as it
    /// was.
    Busy,
    /// The item is on the clipboard, but the window to paste into is gone
    /// or does not take keys from this app.
    NotPasted,
    /// Windows refused. Holds the code it gave.
    Failed(i32),
}

impl PasteError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::ItemGone => Text::ClipItemGone.get(lang).to_owned(),
            Self::Busy => Text::ClipBusy.get(lang).to_owned(),
            Self::NotPasted => Text::ClipNotPasted.get(lang).to_owned(),
            Self::Failed(code) => Text::ClipFailed.with_code(lang, Some(*code)),
        }
    }
}

/// Which kinds of content a clipboard change offers, told from its
/// formats alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holds {
    pub files: bool,
    pub text: bool,
    pub picture: bool,
}

/// A look at the clipboard that reads nothing of what was copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glance {
    /// The number Windows gives this state of the clipboard.
    pub sequence: u32,
    pub signals: Signals,
    /// This app put the content there itself.
    pub own: bool,
    pub holds: Holds,
}

/// How much of one copy is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadLimits {
    /// Bytes one copy may take once it is kept.
    pub max_bytes: usize,
    /// Pixels a picture may have.
    pub max_pixels: usize,
    /// Files one copy may name.
    pub max_files: usize,
}

/// The form in which the clipboard held a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureForm {
    Png,
    /// A device-independent bitmap: a header and rows of pixels.
    Dib,
}

/// A picture as the clipboard held it, copied out and not yet looked at.
/// Looking at it takes time, and that time must not be spent while the
/// clipboard is held open and every other program has to wait for it.
#[derive(Clone, PartialEq, Eq)]
pub struct Undeveloped {
    pub form: PictureForm,
    pub bytes: Vec<u8>,
}

impl fmt::Debug for Undeveloped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Undeveloped({:?}, {} bytes)",
            self.form,
            self.bytes.len()
        )
    }
}

/// A copied picture, ready to keep.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// The picture as a PNG file. Compressed, so that a screenshot fits
    /// in the history.
    pub png: Vec<u8>,
    /// Made from the pixels: the same picture gives the same number,
    /// however it was packed.
    pub fingerprint: u64,
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture({}x{})", self.width, self.height)
    }
}

/// One form in which an item goes back on the clipboard.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form<'a> {
    Text(&'a str),
    /// A text that no list of copies may keep: not one of Windows, not one
    /// of another program, and not on another device.
    Secret(&'a str),
    /// The bytes of the clipboard's HTML format.
    Html(&'a [u8]),
    /// The bytes of the clipboard's rich text format.
    Rtf(&'a [u8]),
    /// A picture as a PNG file. The port also offers it as a bitmap, for
    /// programs that paste nothing else.
    Png(&'a [u8]),
    Files(&'a [PathBuf]),
}

impl fmt::Debug for Form<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Secret(_) => f.write_str("Secret(..)"),
            Self::Html(data) => write!(f, "Html({} bytes)", data.len()),
            Self::Rtf(data) => write!(f, "Rtf({} bytes)", data.len()),
            Self::Png(data) => write!(f, "Png({} bytes)", data.len()),
            Self::Files(paths) => write!(f, "Files({})", paths.len()),
        }
    }
}

/// The window a paste goes into, by the number Windows knows it by. It
/// means nothing by itself; the port that gave it takes it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PasteTarget(pub isize);

/// Windows reports clipboard changes for as long as this lives.
pub trait Subscription {}

/// The clipboard, held open. No program can change it until this is
/// dropped, so what is read belongs to what the glance showed. Every
/// other program waits meanwhile: keep it short.
pub trait Session {
    /// What the formats on the clipboard say. An error means they could
    /// not all be told, and then nothing may be read.
    fn glance(&mut self) -> Result<Glance, ReadError>;

    /// The program that put the content there, as the file name of its
    /// process, when Windows tells.
    fn source_app(&mut self) -> Option<String>;

    fn files(&mut self, permit: &Permit, limits: &ReadLimits) -> Result<Vec<PathBuf>, ReadError>;

    /// The plain text and the formatted renderings beside it. A
    /// rendering that is larger than one copy may be is left out.
    fn text(&mut self, permit: &Permit, limits: &ReadLimits) -> Result<CopiedText, ReadError>;

    fn picture(&mut self, permit: &Permit, limits: &ReadLimits) -> Result<Undeveloped, ReadError>;
}

/// Everything the app asks of the clipboard and of the window it pastes
/// into.
pub trait Port {
    /// Which clipboard this is. The answer reaches nothing outside the
    /// process, so a test can make sure of what it holds before it asks
    /// anything else.
    fn backing(&self) -> Backing;

    /// A second port on the same clipboard, for a part of the app that
    /// only reads it.
    fn another(&self) -> Box<dyn Port>;

    /// Asks Windows to report every change of the clipboard. The reports
    /// go to whoever owns the port's window, who answers each one with
    /// [`crate::clipboard::watch::Watch::on_change`].
    fn subscribe(&mut self) -> Result<Box<dyn Subscription>, ReadError>;

    /// The number Windows gives the current state of the clipboard. It
    /// changes with every change. Zero means Windows does not tell.
    fn sequence(&self) -> u32;

    /// Opens the clipboard, waiting a short moment when another program
    /// holds it.
    fn open(&mut self) -> Result<Box<dyn Session + '_>, ReadError>;

    /// Turns a picture that was read into one that can be kept.
    fn develop(&mut self, picture: Undeveloped, limits: &ReadLimits) -> Result<Picture, ReadError>;

    /// Replaces what is on the clipboard by these forms, richest first,
    /// marked so that the change is known as the app's own. When this
    /// fails before anything was replaced, the clipboard is as it was.
    fn write(&mut self, forms: &[Form<'_>]) -> Result<(), PasteError>;

    /// The window the user is working in, unless it is one of the app's
    /// own. Ask before the app takes the keyboard.
    fn focused(&self) -> Option<PasteTarget>;

    /// Gives the keyboard back to `target` and sends it the keys that
    /// paste. This is the one place where the app presses keys for the
    /// user: only ever in answer to their click or key press on an item,
    /// and never from a test. Call it once that key is released: a key
    /// still held would repeat into the window that gets the keyboard.
    fn paste(&mut self, target: PasteTarget) -> Result<(), PasteError>;
}

/// Which clipboard stands behind a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    /// The clipboard of Windows, shared by every program and desktop.
    System,
    /// A clipboard that exists inside this process only.
    #[cfg(any(test, feature = "dev"))]
    Scripted,
}

/// Tries something that another program can be in the way of: up to
/// `attempts` times, with a wait between two tries and none after the
/// last.
pub fn retry<T>(
    attempts: u32,
    mut wait: impl FnMut(),
    mut attempt: impl FnMut() -> Option<T>,
) -> Option<T> {
    for round in 0..attempts {
        if round > 0 {
            wait();
        }
        if let Some(value) = attempt() {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_try_that_works_does_not_wait() {
        let mut waits = 0;
        let got = retry(5, || waits += 1, || Some(7));
        assert_eq!((got, waits), (Some(7), 0));
    }

    #[test]
    fn a_later_try_waits_once_before_each_new_try() {
        let mut waits = 0;
        let mut tries = 0;
        let got = retry(
            5,
            || waits += 1,
            || {
                tries += 1;
                (tries == 3).then_some("open")
            },
        );
        assert_eq!((got, tries, waits), (Some("open"), 3, 2));
    }

    #[test]
    fn trying_stops_at_the_limit_without_a_last_wait() {
        let mut waits = 0;
        let mut tries = 0;
        let got: Option<()> = retry(
            4,
            || waits += 1,
            || {
                tries += 1;
                None
            },
        );
        assert_eq!((got, tries, waits), (None, 4, 3));
    }

    #[test]
    fn no_tries_means_nothing_is_tried() {
        let got: Option<()> = retry(0, || panic!("waited"), || panic!("tried"));
        assert_eq!(got, None);
    }

    #[test]
    fn every_paste_problem_has_a_sentence_in_both_languages() {
        let problems = [
            PasteError::ItemGone,
            PasteError::Busy,
            PasteError::NotPasted,
            PasteError::Failed(-2_147_024_891),
        ];
        for lang in Lang::ALL {
            let sentences: Vec<String> = problems.iter().map(|p| p.sentence(lang)).collect();
            for (at, sentence) in sentences.iter().enumerate() {
                assert!(!sentence.is_empty());
                assert!(!sentences[..at].contains(sentence), "{sentence}");
            }
            assert!(sentences[3].ends_with("(0x80070005)"), "{}", sentences[3]);
        }
    }

    #[test]
    fn debug_output_never_shows_content() {
        let paths = [PathBuf::from(r"C:\Users\jan\geheim.txt")];
        let forms = [
            Form::Text("geheim"),
            Form::Secret("geheim"),
            Form::Html(b"<b>geheim</b>"),
            Form::Rtf(b"{geheim}"),
            Form::Png(b"geheim"),
            Form::Files(&paths),
        ];
        let picture = Picture {
            width: 2,
            height: 1,
            png: b"geheim".to_vec(),
            fingerprint: 0x6765_6865_696d,
        };
        let raw = Undeveloped {
            form: PictureForm::Dib,
            bytes: b"geheim".to_vec(),
        };
        let shown = format!("{forms:?} {picture:?} {raw:?}");
        assert!(
            !shown.contains("geheim") && !shown.contains("jan"),
            "{shown}"
        );
        assert!(shown.contains("Html(13 bytes)"), "{shown}");
        assert!(shown.contains("Picture(2x1)"), "{shown}");
    }
}
