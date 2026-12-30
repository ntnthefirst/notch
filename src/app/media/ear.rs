//! Listening to what plays, for the bars of the waveform.

use super::news::{News, Teller};
use crate::media::listening::{self, Capture, Listening};
use crate::strings::Lang;

pub(super) struct Ear {
    port: Box<dyn Listening>,
    /// How many bars are listened for. Also after listening failed, so
    /// that is not tried again at every frame.
    bands: Option<usize>,
    /// Which start the news has to come from. What is still in the queue
    /// from before it says nothing any more.
    turn: u32,
    levels: Vec<f32>,
}

impl Ear {
    pub fn new(port: Box<dyn Listening>) -> Self {
        Self {
            port,
            bands: None,
            turn: 0,
            levels: Vec::new(),
        }
    }

    /// Listens for `bands` bars, or not at all. Returns whether that is
    /// something new, or the sentence that says why it failed.
    pub fn follow(
        &mut self,
        bands: Option<usize>,
        lang: Lang,
        teller: &Teller,
    ) -> Result<bool, String> {
        if bands == self.bands {
            return Ok(false);
        }
        self.stop();
        self.bands = bands;
        let Some(bands) = bands else {
            return Ok(true);
        };
        let (teller, turn) = (teller.clone(), self.turn);
        let notify =
            move |capture: Capture<'_>| match (listening::sentence(&capture, lang), capture) {
                (Some(sentence), _) => teller.tell(News::Deaf(turn, sentence)),
                (None, Capture::Levels(levels)) => teller.tell(News::Levels(turn, levels.to_vec())),
                (None, Capture::Lost(_)) => {}
            };
        let started = self.port.start(bands, Box::new(notify));
        started.map(|()| true).map_err(|deaf| deaf.sentence(lang))
    }

    /// New bars came in. Returns whether they differ from what shows.
    pub fn heard(&mut self, turn: u32, levels: Vec<f32>) -> bool {
        if turn != self.turn || levels == self.levels {
            return false;
        }
        self.levels = levels;
        true
    }

    /// Listening ended by itself. Returns whether that matters still.
    pub fn lost(&mut self, turn: u32) -> bool {
        if turn != self.turn {
            return false;
        }
        self.levels.clear();
        true
    }

    /// The bars, while there are any.
    pub fn levels(&self) -> Option<&[f32]> {
        (!self.levels.is_empty()).then_some(&self.levels)
    }

    pub fn stop(&mut self) {
        if self.bands.take().is_some() {
            self.port.stop();
            self.turn = self.turn.wrapping_add(1);
        }
        self.levels.clear();
    }
}
