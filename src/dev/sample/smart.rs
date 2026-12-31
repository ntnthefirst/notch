//! The smart layer: what the small notch shows given everything that is
//! going on, what it has learned, and the one offer it makes.

use super::{Content, Moment, State};
use crate::convert::format::ImageFormat;
use crate::convert::plan::Target;
use crate::focus::Nudge;
use crate::smart::context::Offer;
use crate::smart::counters::{Counters, Usage};
use crate::smart::rank::{Music, Shown, Signals, rank};
use crate::smart::restraint::{Appearance, Dismissals, OfferKind, Restraint, Situation};
use crate::strings::{Lang, Text};

/// The layer only weighs what the other pages know: it does not load
/// and it does not fail.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Busy];

const MS_PER_MINUTE: i64 = 60_000;
const MS_PER_DAY: u64 = 24 * 60 * 60_000;
/// The meeting of the calendar sample starts this many minutes after the
/// moment.
const MEETING_IN: i64 = 4;
/// How long ago a conversion finished on a busy day.
const JOB_AGE_MS: u64 = 5_000;

/// What the viewer did in which app, and how often: a page that was
/// opened or a format that was converted to.
const HABITS: [(&str, Usage, &str, u32); 5] = [
    ("msedge.exe", Usage::Page, "media", 9),
    ("explorer.exe", Usage::Page, "tray", 6),
    (
        "explorer.exe",
        Usage::Format,
        Target::Picture(ImageFormat::Jpeg).key(),
        6,
    ),
    ("Code.exe", Usage::Page, "clipboard", 14),
    ("WINWORD.EXE", Usage::Format, Target::PicturesToPdf.key(), 3),
];
/// More apps, for a viewer who has used the notch for a year.
const MORE_APPS: [&str; 15] = [
    "EXCEL.EXE",
    "POWERPNT.EXE",
    "ms-teams.exe",
    "olk.exe",
    "Spotify.exe",
    "firefox.exe",
    "notepad.exe",
    "mspaint.exe",
    "SnippingTool.exe",
    "WindowsTerminal.exe",
    "vlc.exe",
    "Zoom.exe",
    "slack.exe",
    "Photos.exe",
    "Acrobat.exe",
];
const PAGES: [&str; 4] = ["media", "tray", "clipboard", "notes"];

pub struct Sample {
    /// What is going on, as the other pages report it.
    pub signals: Signals,
    /// What the small notch and the tile on the home page show.
    pub shown: Shown,
    /// What was learned about the apps of the viewer.
    pub counters: Counters,
    /// The offer that is on screen.
    pub offer: Option<Appearance>,
    lang: Lang,
}

impl Sample {
    pub fn now_ms(&self) -> u64 {
        Moment::unix_ms()
    }

    /// The words on the offer.
    pub fn offer_label(&self) -> Option<&'static str> {
        let text = match self.offer.as_ref()?.kind {
            OfferKind::Context(offer) => offer.label(),
            OfferKind::Download => Offer::Convert.label(),
            OfferKind::Question => Text::AiQuestion,
            OfferKind::Nudge => Nudge::TEXT,
        };
        Some(text.get(self.lang))
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let lang = self.lang;
        let mut texts: Vec<String> = Vec::new();
        for app in self.counters.summary() {
            let used = app.pages.into_iter().chain(app.formats);
            texts.push(app.app);
            texts.extend(used.map(|used| used.name));
        }
        if self.counters.is_empty() {
            texts.push(Counters::EMPTY.get(lang).to_owned());
        } else {
            let titles = [Usage::Page, Usage::Format].map(Usage::title);
            texts.extend(titles.map(|title| title.get(lang).to_owned()));
        }
        texts.extend(self.offer_label().map(str::to_owned));
        texts
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let now = Moment::unix_ms();
    let meeting = Some(MEETING_IN * MS_PER_MINUTE);
    let (signals, offer) = match state {
        State::Full => {
            let signals = Signals {
                meeting_in_ms: meeting,
                music: Some(Music::Playing),
                ..Signals::default()
            };
            (
                signals,
                Some((OfferKind::Context(Offer::SmallScreen), "msedge.exe")),
            )
        }
        State::Busy => {
            let signals = Signals {
                question_waiting: true,
                meeting_in_ms: meeting,
                call_active: true,
                finished_job_age_ms: Some(JOB_AGE_MS),
                focus_running: false,
                music: Some(Music::Playing),
            };
            (signals, Some((OfferKind::Download, "firefox.exe")))
        }
        State::Empty => (Signals::default(), None),
        State::Waiting | State::Failing => return None,
    };
    let mut counters = Counters::default();
    if state != State::Empty {
        learn(&mut counters, &HABITS, now);
    }
    if state == State::Busy {
        for (index, app) in MORE_APPS.iter().enumerate() {
            let page = PAGES[index % PAGES.len()];
            learn(
                &mut counters,
                &[(app, Usage::Page, page, 3 + index as u32)],
                now,
            );
        }
    }
    let mut restraint = Restraint::new(Dismissals::default());
    if let Some((kind, app)) = offer {
        restraint
            .request(kind, app, Situation::default(), now)
            .ok()?;
    }
    Some(Sample {
        signals,
        shown: rank(&signals, None, now),
        counters,
        offer: restraint.showing().cloned(),
        lang,
    })
}

/// Counts every use on the day before the moment.
fn learn(counters: &mut Counters, habits: &[(&str, Usage, &str, u32)], now: u64) {
    for (app, usage, name, uses) in habits {
        for _ in 0..*uses {
            counters.record(*usage, app, name, now.saturating_sub(MS_PER_DAY));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smart::rank::Topic;

    #[test]
    fn the_meeting_that_is_about_to_start_comes_first() {
        let sample = sample(State::Full, Lang::Nl).unwrap();
        assert_eq!(sample.shown.small.topic, Topic::Meeting);
        assert_eq!(sample.shown.tile.topic, Topic::Music);
        assert_eq!(
            sample.counters.favourite(Usage::Page, "Code.exe"),
            Some("clipboard")
        );
        assert_eq!(sample.counters.summary().len(), 4);
        let offer = sample.offer.as_ref().unwrap();
        assert!(offer.remaining_ms(sample.now_ms()) > 0);
        assert!(sample.offer_label().is_some());
    }

    #[test]
    fn a_question_beats_everything_else() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            assert_eq!(sample.shown.small.topic, Topic::Question);
            assert_eq!(sample.counters.summary().len(), 4 + MORE_APPS.len());
            assert_eq!(sample.offer.as_ref().unwrap().kind, OfferKind::Download);
        }
    }

    #[test]
    fn with_nothing_going_on_the_clock_shows() {
        for lang in Lang::ALL {
            let sample = sample(State::Empty, lang).unwrap();
            assert_eq!(sample.shown.small.topic, Topic::Clock);
            assert!(sample.counters.is_empty() && sample.offer.is_none());
            assert_eq!(sample.texts(), [Counters::EMPTY.get(lang)]);
        }
        assert!(sample(State::Failing, Lang::Nl).is_none());
    }
}
