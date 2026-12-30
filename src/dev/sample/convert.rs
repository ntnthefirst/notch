//! Converting: files that were dropped, what they can be turned into,
//! and how far a job is.

use std::path::{Path, PathBuf};

use super::{Content, State, Words, cast};
use crate::convert::format::{ImageFormat, Kind};
use crate::convert::job::Outcome;
use crate::convert::plan::{self, Abilities, Target};
use crate::smart::counters::Used;
use crate::strings::{Lang, Text};

pub const STATES: &[State] = &State::ALL;

/// How many pictures were converted when there were many.
pub const BUSY_FILES: usize = 24;

/// How far the job is that is still running.
const RUNNING_AT: f32 = 0.4;
/// How often the viewer chose JPG before: often enough to offer it first.
const JPEG_USES: u32 = 6;

/// Where a conversion stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// The files are there and the user has not chosen yet.
    Choosing,
    /// A job runs. `progress` goes from 0 to 1.
    Running {
        target: Target,
        progress: f32,
    },
    Ended {
        target: Target,
        outcome: Outcome,
    },
}

/// A file that was dropped, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub path: PathBuf,
    pub kind: Kind,
}

pub struct Sample {
    pub inputs: Vec<Input>,
    /// What the files can be turned into, the most likely first.
    pub targets: Vec<Target>,
    pub stage: Stage,
    lang: Lang,
}

impl Sample {
    /// The sentence of a job that failed.
    pub fn problem(&self) -> Option<&'static str> {
        match &self.stage {
            Stage::Ended {
                outcome: Outcome::Failed(reason),
                ..
            } => Some(reason.get(self.lang)),
            _ => None,
        }
    }

    /// The new files of a job that worked.
    pub fn made(&self) -> &[PathBuf] {
        match &self.stage {
            Stage::Ended {
                outcome: Outcome::Done(made),
                ..
            } => made,
            _ => &[],
        }
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let files = self
            .inputs
            .iter()
            .map(|input| &input.path)
            .chain(self.made());
        let files = files.map(|file| file.display().to_string());
        let labels = self
            .targets
            .iter()
            .map(|target| target.label().get(self.lang));
        let said = labels.chain(self.problem()).map(str::to_owned);
        files.chain(said).collect()
    }
}

const PNG: Kind = Kind::Picture(Some(ImageFormat::Png));
const SCREENSHOTS: [Words; 3] = [
    Words::new(
        "schermafbeelding-instelscherm.png",
        "screenshot-settings.png",
    ),
    Words::new(
        "schermafbeelding-weekstrook.png",
        "screenshot-week-strip.png",
    ),
    Words::new("schermafbeelding-export.png", "screenshot-export.png"),
];
const QUOTE: Words = Words::new("offerte-zeewind.pdf", "quote-zeewind.pdf");
/// A PDF that cannot be read, for the job that fails.
const DAMAGED: Words = Words::new("scan-contract.pdf", "scan-contract.pdf");
/// The photos of a day out, with a name that does not fit.
const PHOTO: Words = Words::new(
    "foto-van-de-teamdag-aan-het-water-met-iedereen-erop-behalve-daan",
    "photo-of-the-team-day-by-the-water-with-everyone-in-it-except-daan",
);

/// A folder of photos that all became JPG.
fn many(pictures: &Path, lang: Lang) -> (Vec<Input>, Stage) {
    let name = |number: usize, format: ImageFormat| {
        let photo = PHOTO.get(lang);
        pictures.join(format!("{photo}-{number:02}.{}", format.extension()))
    };
    let inputs = (1..=BUSY_FILES).map(|number| Input {
        path: name(number, ImageFormat::Png),
        kind: PNG,
    });
    let made = (1..=BUSY_FILES).map(|number| name(number, ImageFormat::Jpeg));
    let done = Stage::Ended {
        target: Target::Picture(ImageFormat::Jpeg),
        outcome: Outcome::Done(made.collect()),
    };
    (inputs.collect(), done)
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let pictures = Path::new(cast::HOME).join("Pictures");
    let documents = Path::new(cast::HOME).join("Documents").join("Zeewind");
    let input = |folder: &Path, name: &str, kind: Kind| Input {
        path: folder.join(name),
        kind,
    };
    let jpeg = Target::Picture(ImageFormat::Jpeg);
    let (inputs, stage): (Vec<Input>, Stage) = match state {
        State::Empty => (Vec::new(), Stage::Choosing),
        State::Full => {
            let names = SCREENSHOTS.iter();
            let inputs = names.map(|name| input(&pictures, name.get(lang), PNG));
            (inputs.collect(), Stage::Choosing)
        }
        State::Waiting => {
            let running = Stage::Running {
                target: Target::SplitPdf,
                progress: RUNNING_AT,
            };
            (vec![input(&documents, QUOTE.get(lang), Kind::Pdf)], running)
        }
        State::Failing => {
            let failed = Stage::Ended {
                target: Target::SplitPdf,
                outcome: Outcome::Failed(Text::ConvertPdfDamaged),
            };
            (
                vec![input(&documents, DAMAGED.get(lang), Kind::Pdf)],
                failed,
            )
        }
        State::Busy => many(&pictures, lang),
    };
    let kinds: Vec<Kind> = inputs.iter().map(|input| input.kind).collect();
    let used = [Used {
        name: jpeg.key().to_owned(),
        uses: JPEG_USES,
    }];
    // A PC with Word on it.
    let can = Abilities {
        pdf_word: true,
        ..Abilities::default()
    };
    Some(Sample {
        targets: plan::targets(&kinds, &used, &can),
        inputs,
        stage,
        lang,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_can_become_other_pictures_and_the_usual_choice_leads() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            assert_eq!(sample.inputs.len(), SCREENSHOTS.len());
            assert_eq!(sample.stage, Stage::Choosing);
            assert_eq!(sample.targets[0], Target::Picture(ImageFormat::Jpeg));
            assert!(sample.targets.contains(&Target::PicturesToPdf));
            assert!(sample.targets.contains(&Target::Zip));
            assert!(!sample.targets.contains(&Target::Picture(ImageFormat::Png)));
        }
    }

    #[test]
    fn a_job_runs_ends_and_fails() {
        let waiting = sample(State::Waiting, Lang::Nl).unwrap();
        assert!(waiting.targets.contains(&Target::SplitPdf));
        assert!(matches!(waiting.stage, Stage::Running { progress, .. } if progress == RUNNING_AT));
        for lang in Lang::ALL {
            let failing = sample(State::Failing, lang).unwrap();
            assert_eq!(failing.problem(), Some(Text::ConvertPdfDamaged.get(lang)));
            assert!(failing.made().is_empty());
            let busy = sample(State::Busy, lang).unwrap();
            assert_eq!(busy.made().len(), BUSY_FILES);
            assert_eq!(busy.inputs.len(), BUSY_FILES);
            assert!(busy.texts().iter().any(|text| text.chars().count() > 80));
            assert!(busy.problem().is_none());
        }
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(empty.inputs.is_empty() && empty.targets.is_empty());
    }
}
