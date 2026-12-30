//! The clipboard history: one of every kind of content on an ordinary
//! day, and forty items after a long one.

mod copied;

use std::path::PathBuf;

use super::pictures::{chart, window};
use super::{Content, Moment, State, cast};
use crate::clipboard::calc::Decimal;
use crate::clipboard::history::{History, Limits};
use crate::clipboard::item::{Capture, Content as Copied, Image, Item, ItemId, PixelHandle};
use crate::clipboard::privacy::{self, Decision, Signals};
use crate::clipboard::suggest::{self, Suggestion};
use crate::platform::bitmap::Pixels;
use crate::strings::Lang;
use crate::theme::sample::{CLIPPING_HEIGHT, CLIPPING_WIDTH};

pub use copied::{Clip, TODAY};

/// The history lives in memory: it never loads and it never fails.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Busy];

/// How many items a long day leaves.
pub const BUSY_ITEMS: usize = 40;

/// The files that were copied in Explorer.
const FILES: [&str; 2] = [
    r"Documents\Zeewind\offerte-zeewind.pdf",
    r"Documents\Zeewind\planning-november.xlsx",
];
const EXPLORER: &str = "explorer.exe";
const SNIPPING: &str = "SnippingTool.exe";
const SPREADSHEET: &str = "EXCEL.EXE";
/// How long ago the files and the pictures were copied, in minutes.
const FILES_AGO: u64 = 95;
const SCREENSHOT_AGO: u64 = 22;
const CHART_AGO: u64 = 310;

pub struct Sample {
    pub history: History,
    /// The pixels of every copied picture.
    pub pictures: Vec<(PixelHandle, Pixels)>,
    /// How numbers are written where the viewer lives.
    pub decimal: Decimal,
}

impl Sample {
    pub fn picture(&self, handle: PixelHandle) -> Option<&Pixels> {
        let found = self.pictures.iter().find(|(known, _)| *known == handle);
        found.map(|(_, picture)| picture)
    }

    /// What the history offers to do with an item.
    pub fn suggestion(&self, item: &Item) -> Option<Suggestion> {
        suggest::suggest(item, self.decimal)
    }

    fn add(&mut self, content: Copied, app: &str, minutes_ago: u64) -> Option<ItemId> {
        // Nothing in a sample asks to be kept out of the history.
        let Decision::Record(permit) = privacy::decide(&Signals::default()) else {
            return None;
        };
        let capture = Capture {
            content,
            copied_at: Moment::system_time(minutes_ago),
            source_app: Some(app.to_owned()),
        };
        Some(self.history.add(permit, capture).ok()?.id)
    }

    fn add_picture(&mut self, picture: Pixels, app: &str, minutes_ago: u64) -> Option<ItemId> {
        let handle = PixelHandle(self.pictures.len() as u64 + 1);
        let image = Image {
            width: picture.width(),
            height: picture.height(),
            pixels: handle,
            byte_len: picture.bytes().len(),
        };
        self.pictures.push((handle, picture));
        self.add(Copied::Image(image), app, minutes_ago)
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let items = self.history.items().iter();
        items
            .flat_map(|item| {
                let files = match item.content() {
                    Copied::Files(files) => files.as_slice(),
                    Copied::Text(_) | Copied::Image(_) => &[],
                };
                let files = files.iter().map(|file| file.display().to_string());
                let text = item.text().map(str::to_owned);
                let app = item.source_app().map(str::to_owned);
                files.chain(text).chain(app).collect::<Vec<String>>()
            })
            .collect()
    }

    fn pictures(&self) -> Vec<&Pixels> {
        self.pictures.iter().map(|(_, picture)| picture).collect()
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut sample = Sample {
        history: History::new(Limits::default()),
        pictures: Vec::new(),
        decimal: match lang {
            Lang::Nl => Decimal::Comma,
            Lang::En => Decimal::Point,
        },
    };
    let busy = match state {
        State::Full => false,
        State::Busy => true,
        State::Empty => return Some(sample),
        State::Waiting | State::Failing => return None,
    };
    if busy {
        let picture = chart(1, CLIPPING_WIDTH, CLIPPING_HEIGHT)?;
        sample.add_picture(picture, SPREADSHEET, CHART_AGO)?;
        for (text, app, minutes_ago) in copied::long_day(lang) {
            sample.add(Copied::text(text), app, minutes_ago)?;
        }
    }
    let files = FILES.map(|file| PathBuf::from(cast::HOME).join(file));
    sample.add(Copied::Files(files.to_vec()), EXPLORER, FILES_AGO)?;
    for clip in TODAY {
        let id = sample.add(
            Copied::text(clip.text.get(lang)),
            clip.app,
            clip.minutes_ago,
        )?;
        sample.history.set_pinned(id, clip.pinned);
    }
    let picture = window(1, CLIPPING_WIDTH, CLIPPING_HEIGHT)?;
    sample.add_picture(picture, SNIPPING, SCREENSHOT_AGO)?;
    Some(sample)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::item::Kind;

    #[test]
    fn an_ordinary_day_has_every_kind_of_content() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            for kind in Kind::ALL {
                let found = sample
                    .history
                    .items()
                    .iter()
                    .any(|item| item.kind() == kind);
                assert!(found, "no {kind:?} in {}", lang.code());
            }
            for clip in TODAY {
                let text = clip.text.get(lang);
                let item = sample
                    .history
                    .items()
                    .iter()
                    .find(|item| item.text() == Some(text));
                assert_eq!(item.unwrap().kind(), clip.kind, "{text:?}");
            }
            assert_eq!(sample.history.len(), TODAY.len() + 2);
        }
    }

    #[test]
    fn some_items_are_pinned_and_some_come_with_an_offer() {
        let sample = sample(State::Full, Lang::Nl).unwrap();
        let items = sample.history.items();
        assert_eq!(items.iter().filter(|item| item.is_pinned()).count(), 2);
        let offers = items
            .iter()
            .filter(|item| sample.suggestion(item).is_some());
        assert!(offers.count() >= 4);
    }

    #[test]
    fn a_copied_picture_has_its_pixels() {
        let sample = sample(State::Full, Lang::En).unwrap();
        let image = sample
            .history
            .items()
            .iter()
            .find_map(|item| match item.content() {
                Copied::Image(image) => Some(image),
                _ => None,
            });
        let image = image.unwrap();
        let picture = sample.picture(image.pixels).unwrap();
        assert_eq!(
            (picture.width(), picture.height()),
            (image.width, image.height)
        );
        assert_eq!(picture.bytes().len(), image.byte_len);
    }

    #[test]
    fn a_long_day_leaves_forty_items() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            assert_eq!(sample.history.len(), BUSY_ITEMS);
            assert_eq!(sample.pictures().len(), 2);
            assert!(sample.texts().iter().any(|text| text.chars().count() > 300));
            assert!(sample.texts().iter().any(|text| text.lines().count() > 8));
        }
        assert!(sample(State::Empty, Lang::Nl).unwrap().history.is_empty());
    }
}
