//! What the validator reports: where a widget file is wrong, and why.

use crate::strings::{Lang, Text};
use crate::widgets::source::UrlError;
use crate::widgets::template::TemplateError;

/// How the widget itself is named when the problem is not in one field.
const ROOT: &str = "widget";

/// The first thing wrong with a widget file.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// The field, as in `elements[2].items[0].label`. Empty when the
    /// problem is with the file as a whole.
    pub path: String,
    pub reason: Reason,
}

/// Why a field, or the whole file, was turned down.
#[derive(Clone, Debug, PartialEq)]
pub enum Reason {
    /// The file is not JSON. Holds the line where reading stopped.
    NotJson(usize),
    TooLarge,
    NeedsObject,
    NeedsText,
    NeedsNumber,
    NeedsWhole,
    NeedsList,
    Missing,
    Unknown,
    Empty,
    /// More characters than this.
    TooLong(usize),
    /// More items than this.
    TooMany(usize),
    /// A number outside these two.
    Range(f64, f64),
    /// Not one of these values.
    OneOf(Vec<&'static str>),
    /// Control characters, or marks that hide or reorder text.
    Characters,
    BadId,
    BadName,
    /// A button with both a link and an action, or with neither.
    OpenOrAction,
    /// Data is used, but there is no source to get it from.
    NeedsSource,
    /// `refresh` on a widget whose data does not refresh.
    NoRefresh,
    /// A tick outside a checklist.
    NeedsChecklist,
    /// A checklist without anything to tick.
    NoChecks,
    Duplicate,
    TooDeep,
    BadDate,
    /// A start that is not before the end.
    DateOrder,
    /// A text per language that misses a language.
    Languages,
    /// Neither a number nor exactly one `{{path}}`.
    OnePlaceholder,
    /// The file asks for a newer version of the format.
    Newer,
    /// A `min` that is not below `max`.
    MinMax,
    Template(TemplateError),
    Url(UrlError),
}

impl Problem {
    pub(super) fn new(path: &str, reason: Reason) -> Self {
        Self {
            path: path.to_owned(),
            reason,
        }
    }

    /// A problem with the file as a whole.
    pub(super) fn whole(reason: Reason) -> Self {
        Self::new("", reason)
    }

    /// A short sentence for whoever wrote the widget, such as
    /// `elements[0].value: moet tekst zijn`.
    pub fn sentence(&self, lang: Lang) -> String {
        let text = |text: Text| text.get(lang);
        let about_field = match &self.reason {
            Reason::NotJson(line) => return format!("{} {line}.", text(Text::WidgetNotJson)),
            Reason::TooLarge => return text(Text::WidgetTooLarge).to_owned(),
            Reason::TooLong(most) => format!("{} {most}", text(Text::WidgetTooLong)),
            Reason::TooMany(most) => format!("{} {most}", text(Text::WidgetTooMany)),
            Reason::Range(least, most) => format!(
                "{} {} - {}",
                text(Text::WidgetRange),
                number(*least),
                number(*most)
            ),
            Reason::OneOf(allowed) => {
                format!("{} {}", text(Text::WidgetOneOf), allowed.join(", "))
            }
            other => text(other.fixed_text()).to_owned(),
        };
        let path = if self.path.is_empty() {
            ROOT
        } else {
            &self.path
        };
        format!("{path}: {about_field}")
    }
}

impl Reason {
    /// The text of a reason that needs nothing filled in.
    const fn fixed_text(&self) -> Text {
        match self {
            Self::NotJson(_) => Text::WidgetNotJson,
            Self::TooLarge => Text::WidgetTooLarge,
            Self::NeedsObject => Text::WidgetNeedsObject,
            Self::NeedsText => Text::WidgetNeedsText,
            Self::NeedsNumber => Text::WidgetNeedsNumber,
            Self::NeedsWhole => Text::WidgetNeedsWhole,
            Self::NeedsList => Text::WidgetNeedsList,
            Self::Missing => Text::WidgetMissing,
            Self::Unknown => Text::WidgetUnknownField,
            Self::Empty => Text::WidgetEmpty,
            Self::TooLong(_) => Text::WidgetTooLong,
            Self::TooMany(_) => Text::WidgetTooMany,
            Self::Range(..) => Text::WidgetRange,
            Self::OneOf(_) => Text::WidgetOneOf,
            Self::Characters => Text::WidgetCharacters,
            Self::BadId => Text::WidgetBadId,
            Self::BadName => Text::WidgetBadName,
            Self::OpenOrAction => Text::WidgetOpenOrAction,
            Self::NeedsSource => Text::WidgetNeedsSource,
            Self::NoRefresh => Text::WidgetNoRefresh,
            Self::NeedsChecklist => Text::WidgetNeedsChecklist,
            Self::NoChecks => Text::WidgetNoChecks,
            Self::Duplicate => Text::WidgetDuplicate,
            Self::TooDeep => Text::WidgetTooDeep,
            Self::BadDate => Text::WidgetBadDate,
            Self::DateOrder => Text::WidgetDateOrder,
            Self::Languages => Text::WidgetLanguages,
            Self::OnePlaceholder => Text::WidgetOnePlaceholder,
            Self::Newer => Text::WidgetNewer,
            Self::MinMax => Text::WidgetMinMax,
            Self::Template(error) => error.text(),
            Self::Url(error) => error.text(),
        }
    }
}

/// A limit as a person writes it: no decimals on a whole number.
fn number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_reasons() -> Vec<Reason> {
        vec![
            Reason::NotJson(3),
            Reason::TooLarge,
            Reason::NeedsObject,
            Reason::NeedsText,
            Reason::NeedsNumber,
            Reason::NeedsWhole,
            Reason::NeedsList,
            Reason::Missing,
            Reason::Unknown,
            Reason::Empty,
            Reason::TooLong(40),
            Reason::TooMany(12),
            Reason::Range(1.0, 4.0),
            Reason::OneOf(vec!["small", "medium", "large"]),
            Reason::Characters,
            Reason::BadId,
            Reason::BadName,
            Reason::OpenOrAction,
            Reason::NeedsSource,
            Reason::NoRefresh,
            Reason::NeedsChecklist,
            Reason::NoChecks,
            Reason::Duplicate,
            Reason::TooDeep,
            Reason::BadDate,
            Reason::DateOrder,
            Reason::Languages,
            Reason::OnePlaceholder,
            Reason::Newer,
            Reason::MinMax,
            Reason::Template(TemplateError::Unclosed),
            Reason::Url(UrlError::NotHttps),
        ]
    }

    #[test]
    fn every_reason_has_its_own_short_sentence_in_both_languages() {
        for lang in Lang::ALL {
            let mut seen = Vec::new();
            for reason in all_reasons() {
                let sentence = Problem::new("elements[0].value", reason.clone()).sentence(lang);
                assert!(sentence.chars().count() < 100, "{reason:?}: {sentence}");
                assert!(!seen.contains(&sentence), "{reason:?}");
                seen.push(sentence);
            }
        }
    }

    #[test]
    fn a_sentence_names_the_field_and_what_is_wrong() {
        let problem = Problem::new("elements[0].value", Reason::NeedsText);
        assert_eq!(
            problem.sentence(Lang::Nl),
            "elements[0].value: moet tekst zijn"
        );
        assert_eq!(
            problem.sentence(Lang::En),
            "elements[0].value: must be text"
        );
    }

    #[test]
    fn limits_are_filled_in() {
        let sentence = |reason| Problem::new("x", reason).sentence(Lang::En);
        assert_eq!(
            sentence(Reason::TooLong(40)),
            "x: has too many characters, at most 40"
        );
        assert_eq!(
            sentence(Reason::TooMany(12)),
            "x: has too many items, at most 12"
        );
        assert_eq!(
            sentence(Reason::Range(1.0, 86400.0)),
            "x: is outside the range 1 - 86400"
        );
        assert_eq!(
            sentence(Reason::Range(0.5, 1e12)),
            "x: is outside the range 0.5 - 1000000000000"
        );
        assert_eq!(
            sentence(Reason::OneOf(vec!["line", "bars"])),
            "x: must be one of: line, bars"
        );
    }

    #[test]
    fn a_problem_with_the_whole_file_is_a_sentence_of_its_own() {
        assert_eq!(
            Problem::whole(Reason::TooLarge).sentence(Lang::Nl),
            "De widget is te groot."
        );
        assert_eq!(
            Problem::whole(Reason::NotJson(7)).sentence(Lang::En),
            "This is not valid JSON. Look at line 7."
        );
        assert_eq!(
            Problem::whole(Reason::NeedsObject).sentence(Lang::En),
            "widget: must be an object"
        );
    }
}
