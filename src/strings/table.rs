//! The text table. Each entry holds the Dutch sentence, then the English one,
//! so a text cannot exist in only one language.

use super::Lang;

macro_rules! texts {
    ($($(#[$doc:meta])* $key:ident => $nl:literal, $en:literal;)+) => {
        /// A sentence the app can show.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Text {
            $($(#[$doc])* $key,)+
        }

        impl Text {
            /// Every text, for tests that check the whole table.
            pub const ALL: &'static [Self] = &[$(Self::$key,)+];

            /// This text in the given language.
            pub const fn get(self, lang: Lang) -> &'static str {
                match (self, lang) {
                    $(
                        (Self::$key, Lang::Nl) => $nl,
                        (Self::$key, Lang::En) => $en,
                    )+
                }
            }
        }
    };
}

texts! {
    /// Followed by the option that was not understood.
    UnknownOption => "Onbekende optie", "Unknown option";
    /// Followed by the option that came without its value.
    MissingValue => "Deze optie mist een waarde", "This option needs a value";
    /// Shown when the app cannot start at all.
    StartFailed => "Notch kon niet starten.", "Notch could not start.";
}
