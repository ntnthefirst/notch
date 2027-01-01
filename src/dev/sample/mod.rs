//! Sample data for the scenes: every page filled with believable content
//! that is the same on every run.
//!
//! Everything in here is made up. The people, the company, the projects,
//! the songs and the files do not exist, addresses end in `example.com`,
//! and every picture is painted in code by [`pictures`]. Real product
//! names stand only where the product is what a page shows: the app a
//! notification came from, the tool of an AI session.
//!
//! Each feature has a module of its own that fills the feature's real
//! model through the same calls the app makes. A sample exists per
//! [`State`] and per language, and all of them agree on one [`Moment`].
//! [`Samples`] lists them, so a scene can be drawn for each one.

pub mod cast;
pub mod moment;
pub mod pictures;

// One module per feature, each also listed in `features!` below. They are
// declared here because rustfmt does not read a module a macro declares.
pub mod ai;
pub mod calendar;
pub mod calls;
pub mod clipboard;
pub mod convert;
pub mod focus;
pub mod mail;
pub mod media;
pub mod notes;
pub mod notifications;
pub mod phone;
pub mod settings;
pub mod shelf;
pub mod smart;
pub mod system;
pub mod widgets;

#[cfg(test)]
mod tests;

pub use moment::Moment;

use crate::platform::bitmap::Pixels;
use crate::strings::Lang;

/// A text in Dutch and in English.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    pub nl: &'static str,
    pub en: &'static str,
}

impl Words {
    pub const fn new(nl: &'static str, en: &'static str) -> Self {
        Self { nl, en }
    }

    /// A text that is the same in both languages, such as a name.
    pub const fn same(text: &'static str) -> Self {
        Self::new(text, text)
    }

    pub const fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Nl => self.nl,
            Lang::En => self.en,
        }
    }
}

/// What a sample shows of its feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    /// An ordinary day: enough content to show every part of the page.
    Full,
    /// Nothing there yet.
    Empty,
    /// Something is on its way: loading, connecting, waiting for an answer.
    Waiting,
    /// Something went wrong, with the sentence the model has for it.
    Failing,
    /// So much content that titles are cut and lists scroll.
    Busy,
}

impl State {
    pub const ALL: [Self; 5] = [
        Self::Full,
        Self::Empty,
        Self::Waiting,
        Self::Failing,
        Self::Busy,
    ];

    /// The name of the state in the names of samples and scenes.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Empty => "empty",
            Self::Waiting => "waiting",
            Self::Failing => "failing",
            Self::Busy => "busy",
        }
    }
}

/// What every sample can tell about itself, for the checks that hold for
/// all of them.
pub trait Content {
    /// Every text of the sample that a page can show.
    fn texts(&self) -> Vec<String>;

    /// Every generated picture of the sample.
    fn pictures(&self) -> Vec<&Pixels> {
        Vec::new()
    }
}

/// Lists the features that have samples. For each `Variant => module`
/// there is a module with `STATES`, the states the feature has, a `Sample`
/// that implements [`Content`], and `sample(state, lang)`, which gives
/// nothing for a state the feature does not have.
macro_rules! features {
    ($($variant:ident => $module:ident,)+) => {
        /// A part of the app that has sample data.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Feature {
            $($variant,)+
        }

        impl Feature {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// The name of the feature in the names of samples and scenes.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($module),)+
                }
            }

            /// The states this feature has a sample for.
            pub const fn states(self) -> &'static [State] {
                match self {
                    $(Self::$variant => $module::STATES,)+
                }
            }
        }

        /// The sample of one feature in one state and one language.
        pub enum Sample {
            $($variant(Box<$module::Sample>),)+
        }

        impl Sample {
            /// Builds a sample. Gives nothing for a state the feature
            /// does not have.
            pub fn build(feature: Feature, state: State, lang: Lang) -> Option<Self> {
                match feature {
                    $(Feature::$variant => {
                        let sample = $module::sample(state, lang)?;
                        Some(Self::$variant(Box::new(sample)))
                    })+
                }
            }

            fn content(&self) -> &dyn Content {
                match self {
                    $(Self::$variant(sample) => sample.as_ref(),)+
                }
            }
        }
    };
}

features! {
    Calendar => calendar,
    Media => media,
    Calls => calls,
    Clipboard => clipboard,
    Notes => notes,
    Notifications => notifications,
    Shelf => shelf,
    Convert => convert,
    Phone => phone,
    Widgets => widgets,
    Ai => ai,
    Focus => focus,
    System => system,
    Smart => smart,
    Settings => settings,
    Mail => mail,
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        self.content().texts()
    }

    fn pictures(&self) -> Vec<&Pixels> {
        self.content().pictures()
    }
}

/// One sample of the catalogue: a feature in a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub feature: Feature,
    pub state: State,
}

impl Entry {
    /// The name of the sample, fit for the name of a scene:
    /// `calendar-busy`.
    pub fn name(self) -> String {
        format!("{}-{}", self.feature.name(), self.state.name())
    }

    /// The sample itself in one language.
    pub fn build(self, lang: Lang) -> Option<Sample> {
        Sample::build(self.feature, self.state, lang)
    }
}

/// The catalogue of samples.
pub struct Samples;

impl Samples {
    /// Every sample, feature after feature.
    pub fn all() -> impl Iterator<Item = Entry> {
        Feature::ALL.iter().flat_map(|feature| Self::of(*feature))
    }

    /// The samples of one feature.
    pub fn of(feature: Feature) -> impl Iterator<Item = Entry> {
        let states = feature.states().iter();
        states.map(move |state| Entry {
            feature,
            state: *state,
        })
    }
}
