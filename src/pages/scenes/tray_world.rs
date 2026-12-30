//! What the tray page is lent in a scene or a test, from the sample data.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::world::World;
use crate::convert::job::Outcome;
use crate::convert::plan::Target;
use crate::dev::sample::{State, convert, phone, shelf};
use crate::pages::tray::model::{
    Conversion, Finished, Link, Note, Offered, Pictures, Received, Sharing, Stage, TrayModel, View,
    name_of,
};
use crate::phone::session::Event;
use crate::platform::bitmap::Pixels;
use crate::platform::thumbnails::{Found, Purpose};
use crate::shelf::kind::Kind;
use crate::shelf::model::ItemId;
use crate::strings::{Lang, Text};

/// The pictures that are ready, by the file they show.
#[derive(Default)]
struct Album {
    ready: Vec<(PathBuf, Arc<Pixels>)>,
    /// The rest is still being made, instead of not there.
    waits: bool,
}

impl Pictures for Album {
    fn find(&self, path: &Path, _purpose: Purpose, _scale: f32) -> Found {
        match self.ready.iter().find(|(known, _)| known == path) {
            Some((_, pixels)) => Found::Ready(Arc::clone(pixels)),
            None if self.waits => Found::Waiting,
            None => Found::Failed,
        }
    }
}

impl Album {
    fn add(&mut self, path: &Path, pixels: Option<Pixels>) {
        let pixels = pixels.map(Arc::new);
        self.ready
            .extend(pixels.map(|pixels| (path.to_owned(), pixels)));
    }
}

/// The files, the conversion and the phone of one moment.
pub struct TrayWorld {
    pub view: View,
    pub shelf: shelf::Sample,
    pub convert: convert::Sample,
    /// What the files are is still being found out.
    pub looking: bool,
    note: Option<Note>,
    /// When a conversion ended, on the clock of the app, and whether it
    /// failed.
    pub finished: Option<(u64, bool)>,
    pub phone: phone::Sample,
    /// Sharing stopped by itself.
    pub ended: bool,
    offered: Vec<Offered>,
    received: Vec<Received>,
    /// The files to convert, as the page is lent them.
    inputs: Vec<PathBuf>,
    album: Album,
}

fn known<T>(sample: Option<T>) -> T {
    match sample {
        Some(sample) => sample,
        None => panic!("the samples have no such state"),
    }
}

impl TrayWorld {
    /// The page on `view`, with that view in `state` and the others as
    /// usual.
    pub fn new(lang: Lang, view: View, state: State) -> Self {
        let of = |other: View| if other == view { state } else { State::Full };
        let shelf = known(shelf::sample(of(View::Shelf), lang));
        let convert = known(convert::sample(of(View::Convert), lang));
        let phone = known(phone::sample(of(View::Phone), lang));
        let mut album = Album {
            waits: of(View::Shelf) == State::Waiting,
            ..Album::default()
        };
        for (id, pixels) in &shelf.thumbnails {
            if let Some(item) = shelf.shelf.get(*id) {
                album.add(&item.path, Some(pixels.clone()));
            }
        }
        let inputs = convert.inputs.iter().map(|input| &input.path);
        for (path, seed) in inputs.chain(convert.made()).zip(1..) {
            let kind = Kind::of(&name_of(path), false);
            album.add(path, shelf::thumbnail(kind, false, seed));
        }
        let offered = phone.offered.iter().zip(0..);
        let offered = offered.map(|(file, index)| Offered {
            name: file.name.clone(),
            fetched: index == 0,
        });
        let received = phone.received.iter().rev().filter_map(|event| match event {
            Event::FileReceived { name, bytes } => Some(Received {
                path: Path::new(r"C:\Users\sample\Downloads").join(name),
                bytes: *bytes,
            }),
            Event::FileDownloaded { .. } | Event::Stopped(_) => None,
        });
        Self {
            view,
            offered: offered.collect(),
            received: received.collect(),
            shelf,
            inputs: convert
                .inputs
                .iter()
                .map(|input| input.path.clone())
                .collect(),
            convert,
            looking: false,
            note: None,
            finished: None,
            phone,
            ended: false,
            album,
        }
    }

    /// The page on `view`, busy, with something to say about it.
    pub fn with_problem(lang: Lang, view: View, problem: Text) -> Self {
        let state = match view {
            View::Convert => State::Waiting,
            View::Shelf | View::Phone => State::Full,
        };
        let mut world = Self::new(lang, view, state);
        world.shelf.problem = Some(problem.get(lang));
        world
    }

    /// A document to convert on a PC without Office.
    pub fn without_office(lang: Lang) -> Self {
        let mut world = Self::new(lang, View::Convert, State::Full);
        let documents = world.shelf.shelf.items().iter();
        let mut documents = documents.filter(|item| item.kind == Kind::Document);
        world.inputs = documents
            .next()
            .map(|item| item.path.clone())
            .into_iter()
            .collect();
        world.convert.targets = vec![Target::Zip];
        world.note = Some(Note::Lacking(Text::ConvertPdfNeedsOffice));
        world
    }

    /// Only the files that fit in one row.
    #[must_use]
    pub fn few(mut self) -> Self {
        const FEW: usize = 4;
        let items = self.shelf.shelf.items().iter();
        let rest: Vec<ItemId> = items.skip(FEW).map(|item| item.id).collect();
        self.shelf.shelf.remove(&rest);
        self.shelf.shelf.clear_selection();
        self
    }

    /// Only the first file with a picture is chosen.
    #[must_use]
    pub fn one_chosen(mut self) -> Self {
        let first = self.shelf.thumbnails.first().map(|(id, _)| *id);
        self.shelf.shelf.select(first.as_slice());
        self
    }

    /// Nothing went to or from the phone yet.
    #[must_use]
    pub fn no_traffic(mut self) -> Self {
        self.offered.clear();
        self.received.clear();
        self
    }

    fn finished(&self) -> Option<Finished<'_>> {
        let (at_ms, failed) = self.finished?;
        Some(Finished {
            at_ms,
            name: self.inputs.first()?.file_name()?.to_str()?,
            files: self.inputs.len(),
            failed,
        })
    }

    pub(super) fn lend(&self) -> TrayModel<'_> {
        let targets = &self.convert.targets;
        let stage = match &self.convert.stage {
            _ if self.looking => Stage::Looking,
            convert::Stage::Choosing => Stage::Choosing {
                targets,
                note: self.note,
            },
            convert::Stage::Running { target, progress } => Stage::Running {
                target: *target,
                done: *progress,
            },
            convert::Stage::Ended { outcome, .. } => match outcome {
                Outcome::Done(made) => Stage::Done { made },
                Outcome::Failed(reason) => Stage::Choosing {
                    targets,
                    note: Some(Note::Failed(*reason)),
                },
                Outcome::Cancelled => Stage::Choosing {
                    targets,
                    note: None,
                },
            },
        };
        let link = match (&self.phone.code, self.phone.problem) {
            _ if self.ended => Link::Ended,
            (Some(code), _) => Link::Open(code),
            (None, Some(_)) => Link::Failed(Text::PhoneNoNetwork),
            (None, None) => Link::Starting,
        };
        TrayModel {
            view: self.view,
            shelf: &self.shelf.shelf,
            problem: self.shelf.problem,
            conversion: Conversion {
                inputs: &self.inputs,
                stage,
            },
            sharing: Sharing {
                stage: link,
                offered: &self.offered,
                received: &self.received,
            },
            finished: self.finished(),
            pictures: &self.album,
        }
    }
}

impl World {
    /// A conversion ended `age_ms` ago.
    #[must_use]
    pub fn with_finished_job(self, age_ms: u64, failed: bool) -> Self {
        let mut tray = TrayWorld::new(self.lang, View::Shelf, State::Full);
        tray.finished = Some((self.now_ms().saturating_sub(age_ms), failed));
        self.with_tray(tray)
    }

    #[must_use]
    pub fn with_tray(mut self, tray: TrayWorld) -> Self {
        self.tray = Some(tray);
        self
    }
}
