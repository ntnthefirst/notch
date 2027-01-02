//! The text table. Each entry holds the Dutch sentence, then the English one,
//! so a text cannot exist in only one language. The entries stand in a file
//! per subject under `table`; a new one goes in the file of its subject.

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

/// Puts the entries of the subjects behind each other, one subject at a time,
/// and makes the table of the whole list: an enum cannot be made in parts.
macro_rules! gather {
    ([$next:ident $($left:ident)*] $($gathered:tt)*) => {
        $next! { [$($left)*] $($gathered)* }
    };
    ([] $($gathered:tt)*) => {
        texts! { $($gathered)* }
    };
}

#[macro_use]
mod ai;
#[macro_use]
mod app;
#[macro_use]
mod calendar;
#[macro_use]
mod calendar_accounts;
#[macro_use]
mod calls;
#[macro_use]
mod clipboard;
#[macro_use]
mod convert;
#[macro_use]
mod focus;
#[macro_use]
mod home;
#[macro_use]
mod mail;
#[macro_use]
mod media;
#[macro_use]
mod notes;
#[macro_use]
mod notifications;
#[macro_use]
mod pages;
#[macro_use]
mod phone;
#[macro_use]
mod prefs;
#[macro_use]
mod reader;
#[macro_use]
mod smart;
#[macro_use]
mod system;
#[macro_use]
mod tray;
#[macro_use]
mod updates;
#[macro_use]
mod widgets;

gather! {
    [
        app
        smart
        focus
        clipboard
        phone
        calendar
        calendar_accounts
        notifications
        notes
        ai
        convert
        tray
        widgets
        system
        pages
        home
        media
        calls
        reader
        prefs
        mail
        updates
    ]
}
