//! The file tray: a handful of files with small pictures of them, a file
//! that is gone, and forty files when it is full of them.

use std::path::{Path, PathBuf};

use super::pictures::{cover, page, window};
use super::{Content, Moment, State, Words, cast};
use crate::platform::bitmap::Pixels;
use crate::shelf::kind::Kind;
use crate::shelf::model::{Facts, ItemId, Shelf};
use crate::shelf::store::note_sentence;
use crate::storage::Note;
use crate::strings::Lang;
use crate::theme::sample::THUMBNAIL_SIDE;

/// Waiting is the time before the small pictures are made.
pub const STATES: &[State] = &State::ALL;

/// How many files there are when the tray is full of them.
pub const BUSY_FILES: usize = 40;

const KB: u64 = 1_024;
/// How far apart the files were put in the tray, in minutes.
const MINUTES_APART: u64 = 7;
/// Every this many files, one has gone since it was put in the tray.
const GONE_EVERY: usize = 9;

/// A file in the tray: where it is below the home folder, how large it
/// is, and whether it is still there.
struct Kept {
    file: Words,
    size_kb: u64,
    gone: bool,
}

const fn kept(nl: &'static str, en: &'static str, size_kb: u64) -> Kept {
    Kept {
        file: Words::new(nl, en),
        size_kb,
        gone: false,
    }
}

/// The folder among the files, by the end of its name.
const FOLDER: &str = "Zeewind";

/// The oldest first.
const FILES: &[Kept] = &[
    kept(r"Documents\Zeewind", r"Documents\Zeewind", 0),
    kept(
        r"Pictures\schets-weekstrook.jpg",
        r"Pictures\sketch-week-strip.jpg",
        2_310,
    ),
    kept(
        r"Pictures\schermafbeelding-instelscherm.png",
        r"Pictures\screenshot-settings.png",
        412,
    ),
    kept(
        r"Documents\Zeewind\offerte-zeewind.pdf",
        r"Documents\Zeewind\quote-zeewind.pdf",
        188,
    ),
    kept(
        r"Documents\Zeewind\planning-november.xlsx",
        r"Documents\Zeewind\schedule-november.xlsx",
        46,
    ),
    kept(r"Downloads\lettertypen.zip", r"Downloads\fonts.zip", 9_870),
    Kept {
        gone: true,
        ..kept(
            r"Downloads\notulen-oktober.docx",
            r"Downloads\minutes-october.docx",
            0,
        )
    },
];

/// What the files of a long project are called, and what they are.
const SUBJECTS: [Words; 6] = [
    Words::new("verslag-kwartaal-3", "report-quarter-3"),
    Words::new("schermontwerp-instellingen", "screen-design-settings"),
    Words::new(
        "notulen-van-het-overleg-over-de-oplevering-met-alle-open-punten-en-afspraken",
        "minutes-of-the-meeting-about-the-delivery-with-all-open-points-and-actions",
    ),
    Words::new("begroting-2027", "budget-2027"),
    Words::new("foto-teamdag", "photo-team-day"),
    Words::new("presentatie-demo", "presentation-demo"),
];
const EXTENSIONS: [&str; 6] = ["pdf", "png", "docx", "xlsx", "jpg", "pptx"];
/// The size of the first of them in KB, and how much each next one adds.
const PROJECT_SIZE_KB: u64 = 40;
const PROJECT_SIZE_STEP_KB: u64 = 173;

pub struct Sample {
    pub shelf: Shelf,
    /// The small pictures that are ready, by the file they show.
    pub thumbnails: Vec<(ItemId, Pixels)>,
    /// The sentence that stands in the tray when its list could not be
    /// used.
    pub problem: Option<&'static str>,
}

impl Sample {
    pub fn thumbnail(&self, id: ItemId) -> Option<&Pixels> {
        let found = self.thumbnails.iter().find(|(known, _)| *known == id);
        found.map(|(_, picture)| picture)
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let items = self.shelf.items().iter();
        let paths = items.map(|item| item.path.display().to_string());
        paths.chain(self.problem.map(str::to_owned)).collect()
    }

    fn pictures(&self) -> Vec<&Pixels> {
        self.thumbnails.iter().map(|(_, picture)| picture).collect()
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut files: Vec<(PathBuf, u64, bool)> = Vec::new();
    if state == State::Busy {
        files.extend(project(lang));
    }
    if !matches!(state, State::Empty | State::Failing) {
        let home = Path::new(cast::HOME);
        let ordinary = FILES.iter().map(|file| {
            let path = home.join(file.file.get(lang));
            (path, file.size_kb, file.gone)
        });
        files.extend(ordinary);
    }
    let count = files.len() as u64;
    let saved = files.iter().zip(1..).map(|((path, ..), place)| {
        let added = Moment::minutes_ago((count - place + 1) * MINUTES_APART);
        (path.clone(), added)
    });
    let look = |path: &Path| {
        let (_, size_kb, gone) = files.iter().find(|(known, ..)| known == path)?;
        let folder = path.ends_with(FOLDER);
        (!gone).then_some(Facts {
            folder,
            size: (!folder).then_some(size_kb * KB),
        })
    };
    let mut shelf = Shelf::restore(saved, look);
    let mut thumbnails = Vec::new();
    if state != State::Waiting {
        for (item, seed) in shelf.items().iter().zip(1..) {
            let picture = thumbnail(item.kind, item.missing, seed);
            thumbnails.extend(picture.map(|picture| (item.id, picture)));
        }
    }
    if state == State::Full {
        let pictures = shelf.items().iter().filter(|item| item.kind == Kind::Image);
        let chosen: Vec<ItemId> = pictures.map(|item| item.id).collect();
        shelf.select(&chosen);
    }
    let damaged = Note::Damaged { kept_as: None };
    Some(Sample {
        shelf,
        thumbnails,
        problem: (state == State::Failing).then(|| note_sentence(&damaged, lang)),
    })
}

/// The small picture of a file: pictures and PDFs have one, the rest is
/// shown by its icon.
pub fn thumbnail(kind: Kind, missing: bool, seed: u64) -> Option<Pixels> {
    if missing {
        return None;
    }
    match kind {
        Kind::Image if seed % 2 == 0 => cover(seed as usize, THUMBNAIL_SIDE),
        Kind::Image => window(seed, THUMBNAIL_SIDE, THUMBNAIL_SIDE),
        Kind::Pdf => page(seed, THUMBNAIL_SIDE, THUMBNAIL_SIDE),
        _ => None,
    }
}

/// The files of a long project, enough to fill the tray.
fn project(lang: Lang) -> Vec<(PathBuf, u64, bool)> {
    let folder = Path::new(cast::HOME).join("Documents").join("Zeewind");
    let names = SUBJECTS.iter().cycle().zip(EXTENSIONS.iter().cycle());
    names
        .take(BUSY_FILES - FILES.len())
        .enumerate()
        .map(|(index, (subject, extension))| {
            let version = index / SUBJECTS.len() + 1;
            let name = format!("{}-v{version}.{extension}", subject.get(lang));
            let size_kb = PROJECT_SIZE_KB + PROJECT_SIZE_STEP_KB * index as u64;
            (
                folder.join(name),
                size_kb,
                index % GONE_EVERY == GONE_EVERY - 1,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_holds_files_a_folder_and_one_that_is_gone() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let items = sample.shelf.items();
            assert_eq!(items.len(), FILES.len());
            assert_eq!(items[0].kind, Kind::Folder);
            assert_eq!(items.iter().filter(|item| item.missing).count(), 1);
            assert_eq!(sample.shelf.selected_count(), 2);
            assert_eq!(sample.thumbnails.len(), 3);
            let picture = items.iter().find(|item| item.kind == Kind::Pdf).unwrap();
            assert_eq!(
                sample.thumbnail(picture.id).unwrap().width(),
                THUMBNAIL_SIDE
            );
            assert!(items.iter().all(|item| item.added_ms < Moment::unix_ms()));
            assert!(sample.problem.is_none());
        }
    }

    #[test]
    fn a_full_tray_has_forty_files_with_names_that_do_not_fit() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            let items = sample.shelf.items();
            assert_eq!(items.len(), BUSY_FILES);
            assert!(items.iter().any(|item| item.name.chars().count() > 70));
            assert!(items.iter().filter(|item| item.missing).count() >= 3);
            assert!(sample.thumbnails.len() >= 10);
        }
    }

    #[test]
    fn the_other_states_show_what_they_are_named_for() {
        let waiting = sample(State::Waiting, Lang::Nl).unwrap();
        assert_eq!(waiting.shelf.items().len(), FILES.len());
        assert!(waiting.thumbnails.is_empty());
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(empty.shelf.is_empty() && empty.problem.is_none());
        for lang in Lang::ALL {
            let failing = sample(State::Failing, lang).unwrap();
            assert!(failing.shelf.is_empty());
            assert!(!failing.problem.unwrap().is_empty());
        }
    }
}
