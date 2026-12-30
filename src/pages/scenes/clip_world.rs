//! What the clipboard page is lent in a scene or a test, from the sample
//! data.

use std::sync::Arc;

use crate::clipboard::item::Image;
use crate::dev::sample::{State, clipboard};
use crate::pages::clipboard::{ClipModel, Pictures};
use crate::platform::bitmap::Pixels;
use crate::platform::thumbnails::Found;
use crate::strings::{Lang, Text};

/// The history of one moment.
pub struct ClipWorld {
    pub sample: clipboard::Sample,
    pub paused: bool,
    pub problem: Option<&'static str>,
    /// The pictures are still being decoded.
    pub waiting: bool,
    pictures: Vec<(u64, Arc<Pixels>)>,
}

impl ClipWorld {
    /// The sample in `state`. A failing clipboard has nothing and says
    /// why; a waiting one has its pictures still to come.
    pub fn new(lang: Lang, state: State) -> Self {
        let base = match state {
            State::Busy => State::Busy,
            State::Empty | State::Failing => State::Empty,
            State::Full | State::Waiting => State::Full,
        };
        let Some(sample) = clipboard::sample(base, lang) else {
            panic!("the samples have no such state");
        };
        let pictures = sample.pictures.iter();
        let pictures = pictures
            .map(|(handle, pixels)| (handle.0, Arc::new(pixels.clone())))
            .collect();
        let problem = (state == State::Failing).then(|| Text::ClipBusy.get(lang));
        Self {
            sample,
            paused: false,
            problem,
            waiting: state == State::Waiting,
            pictures,
        }
    }

    pub(super) fn lend(&self) -> ClipModel<'_> {
        ClipModel {
            history: &self.sample.history,
            paused: self.paused,
            problem: self.problem,
            pictures: self,
        }
    }
}

impl Pictures for ClipWorld {
    fn find(&self, image: &Image, _longest: u32) -> Found {
        let found = self.pictures.iter().find(|(id, _)| *id == image.pixels.0);
        match found {
            _ if self.waiting => Found::Waiting,
            Some((_, pixels)) => Found::Ready(Arc::clone(pixels)),
            None => Found::Failed,
        }
    }
}
