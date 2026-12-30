//! Every sentence the app shows, in Dutch and English.
//!
//! Dutch is the reference: short, plain and informal. The language follows
//! the Windows display language.

mod table;

pub use table::Text;

impl Text {
    /// The text, with the code Windows gave behind it when there is one.
    /// The code is for looking up what went wrong; the text says enough
    /// without it.
    pub fn with_code(self, lang: Lang, code: Option<i32>) -> String {
        let text = self.get(lang);
        match code {
            Some(code) => format!("{text} ({code:#010x})"),
            None => text.to_owned(),
        }
    }
}

/// A language the app speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Nl,
    En,
}

impl Lang {
    /// Both languages, for code that has to cover each of them.
    pub const ALL: [Self; 2] = [Self::Nl, Self::En];

    /// Picks the language for a list of Windows language tags such as
    /// `nl-BE`, most preferred first. The first tag the app speaks wins;
    /// anything else falls back to English.
    pub fn from_tags<S: AsRef<str>>(tags: &[S]) -> Self {
        tags.iter()
            .find_map(|tag| Self::from_tag(tag.as_ref()))
            .unwrap_or(Self::En)
    }

    fn from_tag(tag: &str) -> Option<Self> {
        let primary = tag.split(['-', '_']).next().unwrap_or(tag);
        if primary.eq_ignore_ascii_case("nl") {
            Some(Self::Nl)
        } else if primary.eq_ignore_ascii_case("en") {
            Some(Self::En)
        } else {
            None
        }
    }

    /// The short code used in file names and settings.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Nl => "nl",
            Self::En => "en",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dutch_regions_are_dutch() {
        assert_eq!(Lang::from_tags(&["nl-BE"]), Lang::Nl);
        assert_eq!(Lang::from_tags(&["nl-NL", "en-US"]), Lang::Nl);
        assert_eq!(Lang::from_tags(&["NL"]), Lang::Nl);
    }

    #[test]
    fn english_regions_are_english() {
        assert_eq!(Lang::from_tags(&["en-GB", "nl-BE"]), Lang::En);
    }

    #[test]
    fn the_first_language_the_app_speaks_wins() {
        assert_eq!(Lang::from_tags(&["fr-BE", "nl-BE", "en-US"]), Lang::Nl);
    }

    #[test]
    fn unknown_or_missing_languages_fall_back_to_english() {
        assert_eq!(Lang::from_tags(&["fr-FR", "de-DE"]), Lang::En);
        assert_eq!(Lang::from_tags::<&str>(&[]), Lang::En);
        // "nln" is not Dutch just because it starts with the same letters.
        assert_eq!(Lang::from_tags(&["nln-XX"]), Lang::En);
    }

    #[test]
    fn every_text_exists_in_both_languages() {
        for text in Text::ALL {
            for lang in Lang::ALL {
                let sentence = text.get(lang);
                assert!(!sentence.trim().is_empty(), "{text:?} in {lang:?}");
                assert_eq!(sentence, sentence.trim(), "{text:?} in {lang:?}");
            }
        }
    }

    #[test]
    fn a_code_goes_behind_the_text() {
        let failed = Text::StartFailed;
        assert_eq!(failed.with_code(Lang::En, None), "Notch could not start.");
        assert_eq!(
            failed.with_code(Lang::Nl, Some(-2_147_467_259)),
            "Notch kon niet starten. (0x80004005)"
        );
    }

    #[test]
    fn no_text_contains_emoji_or_pictographs() {
        for text in Text::ALL {
            for lang in Lang::ALL {
                let found = text.get(lang).chars().find(|c| *c as u32 >= 0x2190);
                assert_eq!(found, None, "{text:?} in {lang:?}");
            }
        }
    }
}
