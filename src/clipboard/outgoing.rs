//! What goes on the clipboard when an item is written back, and in which
//! order.
//!
//! A program that pastes takes the first format it understands, so the
//! order is the order of preference: richest first. Before everything
//! comes the mark that says the app wrote this itself, so that the change
//! is not recorded as a new copy.
//!
//! This is the plan only. Carrying it out belongs to the Windows side.

use std::borrow::Cow;

use super::formats::{self, NAME_HTML, NAME_OWN, NAME_PNG, NAME_RTF};
use super::port::Form;
use super::privacy::{FORMAT_EXCLUDE_FROM_MONITORS, FORMAT_HISTORY_FLAG};
use super::wire;

/// What the mark holds. Only its being there is looked at; the clipboard
/// takes no format without content.
const OWN_MARK: &[u8] = &[1];
/// Whether a copy may travel to the user's other devices.
const NAME_CLOUD_FLAG: &str = "CanUploadToCloudClipboard";
/// The number zero, as the flags about keeping a copy hold it.
const NO: &[u8] = &[0; 4];

/// The format a block is offered as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// One of the formats with a fixed number.
    Fixed(u32),
    /// A format known by its registered name.
    Named(&'static str),
}

/// The bytes of one block.
#[derive(Clone, PartialEq, Eq)]
pub enum Payload<'a> {
    /// These bytes as they are.
    Bytes(Cow<'a, [u8]>),
    /// The picture in this PNG file, unpacked as a bitmap.
    BitmapOf(&'a [u8]),
}

/// One block to put on the clipboard.
#[derive(Clone, PartialEq, Eq)]
pub struct Block<'a> {
    pub slot: Slot,
    pub payload: Payload<'a>,
}

impl<'a> Block<'a> {
    fn of(slot: Slot, bytes: impl Into<Cow<'a, [u8]>>) -> Self {
        Self {
            slot,
            payload: Payload::Bytes(bytes.into()),
        }
    }
}

/// The blocks that put these forms on the clipboard, in the order they
/// go there. `None` when there is nothing to write or a form cannot be
/// written: then the clipboard must be left as it is.
pub fn plan<'a>(forms: &[Form<'a>]) -> Option<Vec<Block<'a>>> {
    if forms.is_empty() {
        // Writing the mark alone would empty the user's clipboard.
        return None;
    }
    let mut blocks = vec![Block::of(Slot::Named(NAME_OWN), OWN_MARK)];
    for form in forms {
        match *form {
            Form::Text(text) => {
                blocks.push(Block::of(
                    Slot::Fixed(formats::TEXT),
                    wire::text_to_utf16(text),
                ));
            }
            Form::Secret(text) => {
                // The marks come before the text, so nobody sees the one
                // without the other.
                let marks = [
                    FORMAT_EXCLUDE_FROM_MONITORS,
                    FORMAT_HISTORY_FLAG,
                    NAME_CLOUD_FLAG,
                ];
                blocks.extend(marks.map(|name| Block::of(Slot::Named(name), NO)));
                blocks.push(Block::of(
                    Slot::Fixed(formats::TEXT),
                    wire::text_to_utf16(text),
                ));
            }
            Form::Html(data) => {
                blocks.push(Block::of(Slot::Named(NAME_HTML), wire::rich_with_end(data)));
            }
            Form::Rtf(data) => {
                blocks.push(Block::of(Slot::Named(NAME_RTF), wire::rich_with_end(data)));
            }
            Form::Png(png) => {
                if png.is_empty() {
                    return None;
                }
                blocks.push(Block::of(Slot::Named(NAME_PNG), png));
                // For programs that paste pictures as bitmaps only.
                blocks.push(Block {
                    slot: Slot::Fixed(formats::BITMAP),
                    payload: Payload::BitmapOf(png),
                });
            }
            Form::Files(paths) => {
                if paths.is_empty() {
                    return None;
                }
                blocks.push(Block::of(
                    Slot::Fixed(formats::FILES),
                    wire::drop_list_bytes(paths)?,
                ));
            }
        }
    }
    Some(blocks)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// The slot of each block and its bytes, with a bitmap shown as the
    /// PNG file it is made of.
    fn laid_out<'a>(blocks: &'a [Block<'a>]) -> Vec<(Slot, &'a [u8], bool)> {
        blocks
            .iter()
            .map(|block| match &block.payload {
                Payload::Bytes(bytes) => (block.slot, bytes.as_ref(), false),
                Payload::BitmapOf(png) => (block.slot, *png, true),
            })
            .collect()
    }

    const MARK: (Slot, &[u8], bool) = (Slot::Named(NAME_OWN), &[1], false);

    #[test]
    fn nothing_to_write_leaves_the_clipboard_alone() {
        assert!(plan(&[]).is_none());
    }

    #[test]
    fn a_secret_says_that_nobody_may_keep_it() {
        let blocks = plan(&[Form::Secret("x")]).unwrap();
        let named = |name| (Slot::Named(name), &[0_u8; 4][..], false);
        assert_eq!(
            laid_out(&blocks),
            [
                MARK,
                named("ExcludeClipboardContentFromMonitorProcessing"),
                named("CanIncludeInClipboardHistory"),
                named("CanUploadToCloudClipboard"),
                (Slot::Fixed(formats::TEXT), &[b'x', 0, 0, 0][..], false),
            ]
        );
    }

    #[test]
    fn the_mark_comes_first_and_the_forms_follow_in_their_order() {
        let forms = [
            Form::Html(b"<b>vet</b>"),
            Form::Rtf(b"{\\rtf1 vet}"),
            Form::Text("vet"),
        ];
        let blocks = plan(&forms).unwrap();
        assert_eq!(
            laid_out(&blocks),
            [
                MARK,
                (Slot::Named("HTML Format"), &b"<b>vet</b>\0"[..], false),
                (Slot::Named("Rich Text Format"), b"{\\rtf1 vet}\0", false),
                (Slot::Fixed(13), b"v\0e\0t\0\0\0", false),
            ]
        );
    }

    #[test]
    fn a_plain_text_is_the_mark_and_the_text() {
        let blocks = plan(&[Form::Text("")]).unwrap();
        assert_eq!(laid_out(&blocks), [MARK, (Slot::Fixed(13), &[0, 0], false)]);
    }

    #[test]
    fn a_picture_goes_as_its_file_and_then_as_a_bitmap() {
        let png = b"not looked at here";
        let blocks = plan(&[Form::Png(png)]).unwrap();
        assert_eq!(
            laid_out(&blocks),
            [
                MARK,
                (Slot::Named("PNG"), &png[..], false),
                (Slot::Fixed(8), &png[..], true),
            ]
        );
        assert!(plan(&[Form::Png(&[])]).is_none());
    }

    #[test]
    fn files_go_as_the_list_explorer_reads() {
        let paths = [PathBuf::from(r"C:\a.txt"), PathBuf::from(r"D:\b")];
        let blocks = plan(&[Form::Files(&paths)]).unwrap();
        let [mark, list] = laid_out(&blocks)[..] else {
            panic!("two blocks expected");
        };
        assert_eq!(mark, MARK);
        assert_eq!(list.0, Slot::Fixed(15));
        let limits = wire::DropLimits {
            max_files: 2,
            max_bytes: 100,
        };
        assert_eq!(wire::drop_list(list.1, limits), Ok(paths.to_vec()));
    }

    #[test]
    fn files_that_cannot_be_listed_write_nothing_at_all() {
        let empty: [PathBuf; 0] = [];
        assert!(plan(&[Form::Files(&empty)]).is_none());
        let broken = [PathBuf::from(r"C:\a"), PathBuf::from("")];
        // Not even the forms that came before it.
        assert!(plan(&[Form::Text("x"), Form::Files(&broken)]).is_none());
    }

    #[test]
    fn the_mark_is_a_name_the_listing_knows_as_the_apps_own() {
        let blocks = plan(&[Form::Text("x")]).unwrap();
        let Slot::Named(name) = blocks[0].slot else {
            panic!("the mark has a name");
        };
        let mut listing = formats::Listing::default();
        listing.note(0xc123, Some(name), None).unwrap();
        assert!(listing.glance(1).own);
    }

    #[test]
    fn every_fixed_number_and_name_is_one_the_listing_reads_back() {
        let paths = [PathBuf::from(r"C:\a")];
        let forms = [
            Form::Html(b"h"),
            Form::Rtf(b"r"),
            Form::Text("t"),
            Form::Png(b"p"),
            Form::Files(&paths),
        ];
        let mut listing = formats::Listing::default();
        let mut next = 0xc000;
        for block in plan(&forms).unwrap() {
            match block.slot {
                Slot::Fixed(id) => listing.note(id, None, None).unwrap(),
                Slot::Named(name) => {
                    listing.note(next, Some(name), None).unwrap();
                    next += 1;
                }
            }
        }
        assert!(listing.has_text() && listing.has_files() && listing.has_bitmap());
        assert!(listing.html().is_some() && listing.rtf().is_some() && listing.png().is_some());
    }
}
