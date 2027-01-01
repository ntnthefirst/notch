//! From a report that the clipboard changed to an entry in the history.
//!
//! One report gets one look. The look opens the clipboard, sees which
//! formats are there, and asks [`privacy::decide`] before a single byte
//! of what was copied is read. A refusal leaves nothing behind. The
//! clipboard is closed again before anything slow happens.
//!
//! The watch also owns the pictures of the history, so that an item and
//! its pixels always leave together, and it is the way back: it puts an
//! item on the clipboard again and has it pasted.
//!
//! Nothing here logs, and no outcome or error carries what was copied.

use std::path::PathBuf;
use std::time::SystemTime;

use super::history::{History, Limits, Skipped};
use super::item::{Capture, Content, CopiedText, Image, Item, ItemId, PixelHandle};
use super::paste::{self, Offer, PasteMode};
use super::pixels::Store;
use super::port::{
    Form, Holds, PasteError, PasteTarget, Picture, Port, ReadError, ReadLimits, Session,
    Undeveloped,
};
use super::privacy::{self, Decision, Permit, Refusal};
use crate::theme::clipboard::{FILES_MAX, PICTURE_MAX_PIXELS};

#[cfg(test)]
mod tests;

/// What became of one report of a clipboard change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The copy is in the history. `known` says it was there already and
    /// only moved to the front.
    Recorded { id: ItemId, known: bool },
    /// This state of the clipboard was handled before.
    Seen,
    /// The app put it there itself.
    Own,
    /// A privacy signal forbids keeping it. Nothing of it was read.
    Refused(Refusal),
    /// Nothing the history keeps: no text, files or picture, or blank
    /// ones only.
    Nothing,
    /// Larger than one item may be.
    TooLarge,
    /// The clipboard gave nothing. After [`ReadError::Busy`] the change
    /// does not count as handled: answering the same report again later
    /// reads it after all.
    Failed(ReadError),
}

/// The one kind of content that stands for a copy.
enum Taken {
    Files(Vec<PathBuf>),
    Text(CopiedText),
    Picture(Undeveloped),
}

/// The clipboard history, kept up to date from the reports of Windows.
#[derive(Debug)]
pub struct Watch {
    history: History,
    pictures: Store,
    limits: ReadLimits,
    /// The state of the clipboard that was looked at last. Windows can
    /// report one change more than once.
    seen: Option<u32>,
}

impl Default for Watch {
    fn default() -> Self {
        Self::new(Limits::default())
    }
}

impl Watch {
    pub fn new(limits: Limits) -> Self {
        Self {
            history: History::new(limits),
            pictures: Store::default(),
            limits: ReadLimits {
                max_bytes: limits.max_item_bytes.min(limits.max_bytes),
                max_pixels: PICTURE_MAX_PIXELS,
                max_files: FILES_MAX,
            },
            seen: None,
        }
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// The pictures of the history, as PNG files, for drawing them.
    pub fn pictures(&self) -> &Store {
        &self.pictures
    }

    /// Answers one report that the clipboard changed. `now` becomes the
    /// time of the copy.
    pub fn on_change(&mut self, port: &mut dyn Port, now: SystemTime) -> Outcome {
        let number = port.sequence();
        // Zero means Windows does not tell, and then nothing is known to
        // be the same.
        if number != 0 && self.seen == Some(number) {
            return Outcome::Seen;
        }
        match self.look(port, now) {
            Ok(outcome) => outcome,
            Err(ReadError::TooLarge) => Outcome::TooLarge,
            Err(error) => Outcome::Failed(error),
        }
    }

    /// The text on the clipboard, for the user who asks to paste it. The
    /// history does not come into it, and what is marked as private is not
    /// read here either.
    pub fn read_text(&self, port: &mut dyn Port) -> Result<Option<String>, ReadError> {
        let mut session = port.open()?;
        let glance = session.glance()?;
        let Decision::Record(permit) = privacy::decide(&glance.signals) else {
            return Ok(None);
        };
        if !glance.holds.text {
            return Ok(None);
        }
        let text = session.text(&permit, &self.limits)?;
        Ok(Some(text.plain))
    }

    fn look(&mut self, port: &mut dyn Port, now: SystemTime) -> Result<Outcome, ReadError> {
        let (taken, source_app, permit) = {
            let mut session = port.open()?;
            let glance = session.glance()?;
            // Whatever comes of it, this state of the clipboard has had
            // its look.
            self.seen = Some(glance.sequence);
            if glance.own {
                return Ok(Outcome::Own);
            }
            let permit = match privacy::decide(&glance.signals) {
                Decision::Record(permit) => permit,
                Decision::Skip(refusal) => return Ok(Outcome::Refused(refusal)),
            };
            let Some(taken) = take(session.as_mut(), glance.holds, &permit, &self.limits)? else {
                return Ok(Outcome::Nothing);
            };
            (taken, session.source_app(), permit)
        };
        // The clipboard is closed again. What follows may take a moment,
        // and no other program has to wait for it.
        let (content, png) = match taken {
            Taken::Files(paths) => (Content::Files(paths), None),
            Taken::Text(text) => (Content::Text(fit(text, self.limits.max_bytes)?), None),
            Taken::Picture(raw) => {
                let picture = port.develop(raw, &self.limits)?;
                let (image, png) = frame(picture, &self.limits)?;
                (Content::Image(image), Some((image.pixels, png)))
            }
        };
        let capture = Capture {
            content,
            copied_at: now,
            source_app,
        };
        Ok(self.record(permit, capture, png))
    }

    fn record(
        &mut self,
        permit: Permit,
        capture: Capture,
        png: Option<(PixelHandle, Vec<u8>)>,
    ) -> Outcome {
        match self.history.add(permit, capture) {
            Ok(added) => {
                // Only now: a picture the history did not take must not
                // stay behind.
                if let Some((handle, png)) = png {
                    self.pictures.insert(handle, png);
                }
                self.free(&added.evicted);
                Outcome::Recorded {
                    id: added.id,
                    known: added.known,
                }
            }
            Err(Skipped::Blank) => Outcome::Nothing,
            Err(Skipped::TooLarge) => Outcome::TooLarge,
        }
    }

    /// Pins an item or lets it go. Says whether the item exists.
    pub fn set_pinned(&mut self, id: ItemId, pinned: bool) -> bool {
        self.history.set_pinned(id, pinned)
    }

    /// Removes one item and frees its picture. Says whether it existed.
    pub fn delete(&mut self, id: ItemId) -> bool {
        match self.history.delete(id) {
            Some(item) => {
                self.free(&[item]);
                true
            }
            None => false,
        }
    }

    /// Removes every item that is not pinned and frees their pictures.
    pub fn clear(&mut self) {
        let removed = self.history.clear();
        self.free(&removed);
    }

    /// Removes every item, pinned or not.
    pub fn forget_all(&mut self) {
        let removed = self.history.forget_all();
        self.free(&removed);
    }

    /// Puts an item back on the clipboard, in the forms `mode` asks for.
    pub fn copy(&self, port: &mut dyn Port, id: ItemId, mode: PasteMode) -> Result<(), PasteError> {
        let item = self.history.get(id).ok_or(PasteError::ItemGone)?;
        let offers = paste::plan(item, mode);
        let forms: Option<Vec<Form<'_>>> = offers.iter().map(|offer| self.form(offer)).collect();
        port.write(&forms.ok_or(PasteError::ItemGone)?)
    }

    /// Puts an item back on the clipboard and has it pasted into
    /// `target`. No key is sent unless the item got on the clipboard.
    /// Only for a click or key press of the user on that item.
    pub fn paste(
        &self,
        port: &mut dyn Port,
        id: ItemId,
        mode: PasteMode,
        target: PasteTarget,
    ) -> Result<(), PasteError> {
        self.copy(port, id, mode)?;
        port.paste(target)
    }

    fn form<'a>(&'a self, offer: &'a Offer<'a>) -> Option<Form<'a>> {
        Some(match offer {
            Offer::Text(text) => Form::Text(text),
            Offer::Html(data) => Form::Html(data),
            Offer::Rtf(data) => Form::Rtf(data),
            Offer::Image(image) => Form::Png(self.pictures.get(image.pixels)?),
            Offer::Files(paths) => Form::Files(paths),
        })
    }

    fn free(&mut self, items: &[Item]) {
        for item in items {
            if let Content::Image(image) = item.content() {
                self.pictures.remove(image.pixels);
            }
        }
    }
}

/// Reads the one kind of content that stands for this copy. Files come
/// before text and text before a picture: a program that copies a table
/// offers a picture of it as well, and the words are what was meant.
fn take(
    session: &mut dyn Session,
    holds: Holds,
    permit: &Permit,
    limits: &ReadLimits,
) -> Result<Option<Taken>, ReadError> {
    if holds.files {
        let files = session.files(permit, limits)?;
        if !files.is_empty() {
            return Ok(Some(Taken::Files(files)));
        }
    }
    if holds.text {
        let text = session.text(permit, limits)?;
        if !text.plain.trim().is_empty() {
            return Ok(Some(Taken::Text(text)));
        }
    }
    if holds.picture {
        let picture = session.picture(permit, limits)?;
        return Ok(Some(Taken::Picture(picture)));
    }
    Ok(None)
}

/// Makes a text fit in one item. The words always count; formatting that
/// does not fit beside them is left out, the largest first.
fn fit(mut text: CopiedText, max_bytes: usize) -> Result<CopiedText, ReadError> {
    if text.plain.len() > max_bytes {
        return Err(ReadError::TooLarge);
    }
    text.rich.retain(|rich| !rich.data.is_empty());
    loop {
        let formatting: usize = text.rich.iter().map(|rich| rich.data.len()).sum();
        if text.plain.len() + formatting <= max_bytes {
            return Ok(text);
        }
        let largest = (0..text.rich.len()).max_by_key(|&at| text.rich[at].data.len());
        match largest {
            Some(at) => text.rich.remove(at),
            None => return Err(ReadError::TooLarge),
        };
    }
}

/// The history's view of a developed picture, and the file to keep for
/// it. A port is not trusted to have kept to the limits.
fn frame(picture: Picture, limits: &ReadLimits) -> Result<(Image, Vec<u8>), ReadError> {
    let pixels = u64::from(picture.width) * u64::from(picture.height);
    let fits = usize::try_from(pixels).is_ok_and(|pixels| pixels <= limits.max_pixels);
    if !fits || picture.png.len() > limits.max_bytes {
        return Err(ReadError::TooLarge);
    }
    let image = Image {
        width: picture.width,
        height: picture.height,
        pixels: PixelHandle(picture.fingerprint),
        byte_len: picture.png.len(),
    };
    Ok((image, picture.png))
}
