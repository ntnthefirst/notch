//! Which formats a clipboard change holds, and what they add up to.
//!
//! Windows knows every format on the clipboard by a number. A few numbers
//! are fixed. Every other format has a name, and gets its number when a
//! program first registers that name. The privacy signals are such names,
//! so a listing is complete only when every name could be told: a format
//! whose name is unknown might be the one that asks not to be recorded.
//!
//! One format that programs set for privacy is left alone on purpose:
//! `CanUploadToCloudClipboard` says whether a copy may travel to the
//! user's other devices. The history stays in the memory of this PC and
//! goes nowhere, so there is nothing for it to forbid. Anything that
//! would ever send an item elsewhere has to read it first.

use std::ops::RangeInclusive;

use super::port::{Glance, Holds, ReadError};
use super::privacy::{FORMAT_HISTORY_FLAG, Signals};
use crate::theme::clipboard::FORMATS_MAX;

/// Text as UTF-16. Windows offers it for every kind of text a program
/// puts on the clipboard.
pub const TEXT: u32 = 13;
/// A list of files, as Explorer copies them.
pub const FILES: u32 = 15;
/// A picture as a bitmap with its header. Windows offers it for every
/// kind of bitmap a program puts on the clipboard.
pub const BITMAP: u32 = 8;

pub const NAME_HTML: &str = "HTML Format";
pub const NAME_RTF: &str = "Rich Text Format";
/// Pictures as a PNG file. The second name is the one programs that come
/// from other systems use.
pub const NAME_PNG: &str = "PNG";
const NAME_PNG_AS_MIME: &str = "image/png";
/// Marks what this app put on the clipboard itself, so that it is not
/// recorded a second time.
pub const NAME_OWN: &str = "Notch Own Write";

/// The numbers Windows hands out for registered names.
const NAMED: RangeInclusive<u32> = 0xC000..=0xFFFF;

/// Whether a format has a name that must be asked for.
pub fn is_named(id: u32) -> bool {
    NAMED.contains(&id)
}

/// Whether what a format holds matters to the listing, besides its being
/// there.
pub fn has_value(name: &str) -> bool {
    name.eq_ignore_ascii_case(FORMAT_HISTORY_FLAG)
}

/// The formats of one state of the clipboard, noted one by one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    signals: Signals,
    own: bool,
    text: bool,
    files: bool,
    bitmap: bool,
    html: Option<u32>,
    rtf: Option<u32>,
    png: Option<u32>,
    count: usize,
}

impl Listing {
    /// Notes one format. `name` is its registered name, when it has one
    /// and Windows told it. `value` is what it holds, when that matters
    /// and could be read.
    ///
    /// An error means the listing cannot be completed, and then nothing
    /// of this change may be read.
    pub fn note(
        &mut self,
        id: u32,
        name: Option<&str>,
        value: Option<&[u8]>,
    ) -> Result<(), ReadError> {
        if self.count == FORMATS_MAX {
            return Err(ReadError::Unreadable);
        }
        self.count += 1;
        match id {
            TEXT => self.text = true,
            FILES => self.files = true,
            BITMAP => self.bitmap = true,
            _ => {}
        }
        if !is_named(id) {
            return Ok(());
        }
        let name = name.ok_or(ReadError::Unreadable)?;
        self.signals = self.signals.with_format(name, value);
        let is = |known: &str| name.eq_ignore_ascii_case(known);
        if is(NAME_OWN) {
            self.own = true;
        } else if is(NAME_HTML) {
            self.html.get_or_insert(id);
        } else if is(NAME_RTF) {
            self.rtf.get_or_insert(id);
        } else if is(NAME_PNG) || is(NAME_PNG_AS_MIME) {
            self.png.get_or_insert(id);
        }
        Ok(())
    }

    /// What the formats say, for the state of the clipboard with this
    /// number.
    pub fn glance(&self, sequence: u32) -> Glance {
        Glance {
            sequence,
            signals: self.signals,
            own: self.own,
            holds: Holds {
                files: self.files,
                text: self.text,
                picture: self.bitmap || self.png.is_some(),
            },
        }
    }

    pub fn has_text(&self) -> bool {
        self.text
    }

    pub fn has_files(&self) -> bool {
        self.files
    }

    pub fn has_bitmap(&self) -> bool {
        self.bitmap
    }

    /// The number of the HTML format, when it is there.
    pub fn html(&self) -> Option<u32> {
        self.html
    }

    /// The number of the rich text format, when it is there.
    pub fn rtf(&self) -> Option<u32> {
        self.rtf
    }

    /// The number of the format that holds a PNG file, when it is there.
    pub fn png(&self) -> Option<u32> {
        self.png
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::privacy::{
        Decision, FORMAT_EXCLUDE_FROM_MONITORS, FORMAT_VIEWER_IGNORE, HistoryFlag, Refusal, decide,
    };

    /// A listing of formats given as number and name.
    fn listing(formats: &[(u32, Option<&str>)]) -> Result<Listing, ReadError> {
        let mut listing = Listing::default();
        for (id, name) in formats {
            listing.note(*id, *name, None)?;
        }
        Ok(listing)
    }

    fn holds(formats: &[(u32, Option<&str>)]) -> Holds {
        listing(formats).unwrap().glance(1).holds
    }

    #[test]
    fn an_empty_clipboard_holds_nothing() {
        let glance = Listing::default().glance(41);
        assert_eq!(glance.sequence, 41);
        assert_eq!(glance.holds, Holds::default());
        assert_eq!(glance.signals, Signals::default());
        assert!(!glance.own);
    }

    #[test]
    fn the_fixed_numbers_say_what_kind_of_content_there_is() {
        // 1 and 7 are the old text formats, 16 the language of the text.
        let text = holds(&[(TEXT, None), (16, None), (1, None), (7, None)]);
        assert!(text.text && !text.files && !text.picture);
        assert!(holds(&[(FILES, None)]).files);
        // 2 is a bitmap as a handle, 17 the newer bitmap header.
        assert!(holds(&[(2, None), (BITMAP, None), (17, None)]).picture);
        assert_eq!(holds(&[(1, None), (2, None), (17, None)]), Holds::default());
    }

    #[test]
    fn named_formats_are_known_by_name_whatever_their_number_or_case() {
        let seen = listing(&[
            (0xc1a0, Some("html format")),
            (0xc0f3, Some("RICH TEXT FORMAT")),
            (0xc2b5, Some("png")),
            (0xc333, Some("Some Other Format")),
        ])
        .unwrap();
        assert_eq!(seen.html(), Some(0xc1a0));
        assert_eq!(seen.rtf(), Some(0xc0f3));
        assert_eq!(seen.png(), Some(0xc2b5));
        assert!(seen.glance(1).holds.picture);
        assert!(!seen.glance(1).holds.text);
        assert!(!seen.glance(1).own);
    }

    #[test]
    fn a_png_file_under_its_other_name_is_a_picture_too() {
        let seen = listing(&[(0xc005, Some("image/png"))]).unwrap();
        assert_eq!(seen.png(), Some(0xc005));
        // The first one listed is the one that is read.
        let both = listing(&[(0xc005, Some("image/png")), (0xc006, Some("PNG"))]).unwrap();
        assert_eq!(both.png(), Some(0xc005));
    }

    #[test]
    fn the_apps_own_mark_is_seen() {
        let seen = listing(&[(0xc777, Some(NAME_OWN)), (TEXT, None)]).unwrap();
        assert!(seen.glance(1).own);
        assert!(seen.has_text());
    }

    #[test]
    fn every_privacy_format_is_a_signal() {
        let refusal = |formats: &[(u32, Option<&str>)]| match decide(
            &listing(formats).unwrap().glance(1).signals,
        ) {
            Decision::Skip(refusal) => Some(refusal),
            Decision::Record(_) => None,
        };
        assert_eq!(refusal(&[(TEXT, None)]), None);
        assert_eq!(
            refusal(&[(TEXT, None), (0xc100, Some(FORMAT_EXCLUDE_FROM_MONITORS))]),
            Some(Refusal::ExcludedFromMonitors)
        );
        assert_eq!(
            refusal(&[(0xc101, Some("clipboard viewer ignore")), (TEXT, None)]),
            Some(Refusal::ViewerIgnore)
        );
        assert_eq!(FORMAT_VIEWER_IGNORE, "Clipboard Viewer Ignore");
        // The history flag without a value that could be read.
        assert_eq!(
            refusal(&[(0xc102, Some(FORMAT_HISTORY_FLAG))]),
            Some(Refusal::HistoryUnclear)
        );
    }

    #[test]
    fn the_history_flag_is_read_from_its_value() {
        let flag = |value: Option<&[u8]>| {
            let mut listing = Listing::default();
            listing
                .note(0xc102, Some("canincludeinclipboardhistory"), value)
                .unwrap();
            listing.glance(1).signals.history_flag
        };
        assert_eq!(flag(Some(&[0, 0, 0, 0])), HistoryFlag::Value(0));
        assert_eq!(flag(Some(&[1, 0, 0, 0, 9, 9])), HistoryFlag::Value(1));
        assert_eq!(flag(Some(&[1, 0])), HistoryFlag::Unreadable);
        assert_eq!(flag(None), HistoryFlag::Unreadable);
        assert!(has_value("CanIncludeInClipboardHistory"));
        assert!(has_value("CANINCLUDEINCLIPBOARDHISTORY"));
        assert!(!has_value(FORMAT_VIEWER_IGNORE));
        assert!(!has_value(NAME_HTML));
    }

    #[test]
    fn a_value_of_another_format_changes_nothing() {
        let mut listing = Listing::default();
        listing
            .note(0xc001, Some(NAME_HTML), Some(&[0, 0, 0, 0]))
            .unwrap();
        listing.note(TEXT, None, Some(&[0, 0, 0, 0])).unwrap();
        assert_eq!(listing.glance(1).signals, Signals::default());
    }

    #[test]
    fn a_name_that_cannot_be_told_ends_the_listing() {
        // It might be the format that asks not to be recorded.
        for id in [0xc000, 0xc123, 0xffff] {
            assert!(is_named(id));
            assert_eq!(
                listing(&[(TEXT, None), (id, None)]),
                Err(ReadError::Unreadable)
            );
        }
    }

    #[test]
    fn formats_without_a_name_need_none() {
        // The ranges programs use privately, and just outside the names.
        for id in [0x0200, 0x02ff, 0x0300, 0x03ff, 0xbfff, 0x1_0000] {
            assert!(!is_named(id));
            assert_eq!(holds(&[(id, None)]), Holds::default());
        }
    }

    #[test]
    fn more_formats_than_expected_end_the_listing() {
        let mut listing = Listing::default();
        for _ in 0..FORMATS_MAX {
            assert_eq!(listing.note(0x0200, None, None), Ok(()));
        }
        assert_eq!(listing.note(TEXT, None, None), Err(ReadError::Unreadable));
        // The format that did not fit was not counted as seen.
        assert!(!listing.has_text());
    }

    #[test]
    fn a_change_can_hold_every_kind_at_once() {
        let seen = listing(&[
            (0xc010, Some(NAME_PNG)),
            (BITMAP, None),
            (0xc011, Some(NAME_HTML)),
            (TEXT, None),
            (FILES, None),
        ])
        .unwrap();
        let all = Holds {
            files: true,
            text: true,
            picture: true,
        };
        assert_eq!(seen.glance(7).holds, all);
        assert!(seen.has_bitmap() && seen.has_files() && seen.has_text());
    }
}
