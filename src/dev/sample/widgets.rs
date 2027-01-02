//! Widgets: the five that ship with the app, filled with what their
//! sources would give, and two hand-written ones that push the limits.
//!
//! Every widget is a file that goes through the same validator as a file
//! the user wrote.

mod files;

use super::{Content, Moment, State};
use crate::json::{self, Value};
use crate::net::FetchError;
use crate::strings::Lang;
use crate::system::battery::{Battery, Flow};
use crate::widgets::layout::{Item, Layout, View, layout};
use crate::widgets::local::checklist::{self, Ticks};
use crate::widgets::local::countdown;
use crate::widgets::local::system::{self, Health, Memory};
use crate::widgets::model::{Source, Widget};
use crate::widgets::source::SourceError;
use crate::widgets::store::{SkipReason, Skipped};
use crate::widgets::{parse, shipped};

/// Waiting is the time before the first answer of a source on the
/// network.
pub const STATES: &[State] = &State::ALL;

const GB: u64 = 1 << 30;
/// What the PC of the samples is doing.
const HEALTH: Health = Health {
    cpu_percent: Some(23.0),
    memory: Some(Memory {
        total_bytes: 16 * GB,
        free_bytes: 6 * GB + GB / 4,
    }),
    battery: Some(Battery {
        percent: 78,
        flow: Flow::Charging,
        minutes_left: None,
    }),
};
/// The answer of a server that has had enough questions for now.
const TOO_MANY_REQUESTS: u16 = 429;

/// A widget with everything its card is drawn from.
pub struct Card {
    pub widget: Widget,
    /// What its source gave, once it has.
    pub data: Option<Value>,
    /// The items of its checklist that are ticked.
    pub ticks: Ticks,
    /// The sentence on the card when its source gave nothing.
    pub problem: Option<String>,
}

impl Card {
    /// The card as it is laid out for drawing.
    pub fn layout(&self, lang: Lang) -> Layout {
        let view = View {
            data: self.data.as_ref(),
            ticks: &self.ticks,
            lang,
            fahrenheit: false,
        };
        layout(&self.widget, &view)
    }

    fn plain(widget: Widget) -> Self {
        Self {
            widget,
            data: None,
            ticks: Ticks::default(),
            problem: None,
        }
    }

    fn with_data(widget: Widget, data: &str) -> Option<Self> {
        Some(Self {
            data: Some(json::parse(data).ok()?),
            ..Self::plain(widget)
        })
    }
}

pub struct Sample {
    pub cards: Vec<Card>,
    /// A sentence for every file in the folder that is not shown as a
    /// widget.
    pub skipped: Vec<String>,
    lang: Lang,
}

impl Sample {
    /// Every card as it is laid out for drawing.
    pub fn layouts(&self) -> Vec<Layout> {
        self.cards
            .iter()
            .map(|card| card.layout(self.lang))
            .collect()
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let mut texts = self.skipped.clone();
        for card in &self.cards {
            texts.extend(card.problem.clone());
            for item in card.layout(self.lang).items {
                if let Item::Text(run) = item {
                    texts.push(run.text);
                    texts.extend(run.unit);
                }
            }
        }
        texts
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut sample = Sample {
        cards: Vec::new(),
        skipped: Vec::new(),
        lang,
    };
    if state == State::Empty {
        return Some(sample);
    }
    let answered = matches!(state, State::Full | State::Busy);
    let weather = shipped_widget("weather", &files::PLACE, lang)?;
    let stars = shipped_widget("github-stars", &files::REPOSITORY, lang)?;
    let (mut weather, mut stars) = if answered {
        (
            Card::with_data(weather, files::WEATHER)?,
            Card::with_data(stars, files::STARS)?,
        )
    } else {
        (Card::plain(weather), Card::plain(stars))
    };
    if state == State::Failing {
        let unreachable = SourceError::Fetch(FetchError::Unreachable);
        weather.problem = Some(unreachable.sentence(lang));
        stars.problem = Some(SourceError::Status(TOO_MANY_REQUESTS).sentence(lang));
        sample.skipped = vec![skipped(lang)?];
    }
    let health = shipped_widget("system-health", &[], lang)?;
    sample.cards = vec![
        weather,
        countdown(lang)?,
        ticked(lang)?,
        stars,
        Card {
            data: Some(system::data(&HEALTH)),
            ..Card::plain(health)
        },
    ];
    if state == State::Busy {
        let sprint = parse::widget_text(files::SPRINT, lang).ok()?;
        let build = parse::widget_text(files::BUILD, lang).ok()?;
        sample.cards.push(Card::plain(sprint));
        sample
            .cards
            .push(Card::with_data(build, files::BUILD_ANSWER)?);
    }
    Some(sample)
}

/// A widget that ships with the app, with these values for its
/// parameters, read by the validator.
fn shipped_widget(id: &str, params: &[(&str, &str)], lang: Lang) -> Option<Widget> {
    let file = shipped::find(id)?.with_params(params).ok()?;
    parse::widget_text(&file, lang).ok()
}

/// The countdown to the delivery on Friday, seen from the moment.
fn countdown(lang: Lang) -> Option<Card> {
    let name = files::DELIVERY.get(lang);
    let params = [("name", name), ("date", files::DELIVERY_DATE)];
    let widget = shipped_widget("countdown", &params, lang)?;
    let Some(Source::Countdown(to)) = &widget.source else {
        return None;
    };
    let data = countdown::data(to, Moment::countdown()?);
    Some(Card {
        data: Some(data),
        ..Card::plain(widget)
    })
}

/// The checklist of the day with two of its three items done.
fn ticked(lang: Lang) -> Option<Card> {
    let widget = shipped_widget("checklist", &[], lang)?;
    let ticks = Ticks::of(&files::TICKED);
    Some(Card {
        data: Some(checklist::data(&widget, &ticks)),
        ticks,
        ..Card::plain(widget)
    })
}

/// What the page says about a file that is not a widget: the sentence
/// the validator has for it.
fn skipped(lang: Lang) -> Option<String> {
    let problem = parse::widget_text(files::BROKEN, lang).err()?;
    let file = Skipped {
        file: files::BROKEN_NAME.to_owned(),
        reason: SkipReason::Invalid(problem),
    };
    Some(file.sentence(lang))
}

#[cfg(test)]
mod tests;
