//! Offers that fit the app in front: the small screen for a video in a
//! browser, a conversion for files selected in Explorer, a PDF for an Office
//! document, mute and mirror for a meeting app.
//!
//! Two tables hold everything. [`APPS`] says which program is what kind of
//! app, [`RULES`] says what each kind is offered and when. A new app or a
//! new offer is one more row.

use super::app;
use crate::strings::Text;

/// What kind of app is in front, as far as offers care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppClass {
    Browser,
    /// A folder window of Explorer, not its desktop or taskbar.
    Files,
    Word,
    Excel,
    PowerPoint,
    Meeting,
    Other,
}

/// Something the notch can offer for the app in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Offer {
    /// Show the playing video as a small screen in the notch.
    SmallScreen,
    /// Convert the selected files.
    Convert,
    /// Save the open document as a PDF.
    SaveAsPdf,
    MuteMicrophone,
    /// Check the camera picture before joining.
    Mirror,
}

impl Offer {
    pub const ALL: [Self; 5] = [
        Self::SmallScreen,
        Self::Convert,
        Self::SaveAsPdf,
        Self::MuteMicrophone,
        Self::Mirror,
    ];

    /// The words on the offer.
    pub const fn label(self) -> Text {
        match self {
            Self::SmallScreen => Text::OfferSmallScreen,
            Self::Convert => Text::OfferConvert,
            Self::SaveAsPdf => Text::OfferPdf,
            Self::MuteMicrophone => Text::OfferMute,
            Self::Mirror => Text::OfferMirror,
        }
    }
}

/// What the host knows about the window in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foreground<'a> {
    /// The program, as a file name or a full path, with or without `.exe`.
    pub process: &'a str,
    /// The class name of the window.
    pub window_class: &'a str,
    /// This app is the source of a video that is playing.
    pub video_playing: bool,
    /// How many files are selected in this window.
    pub selected_files: usize,
}

struct KnownApp {
    /// File name of the program, lowercase, without `.exe`.
    process: &'static str,
    /// Class the window must have, for programs that own other windows too.
    window_class: Option<&'static str>,
    class: AppClass,
}

const fn known(process: &'static str, class: AppClass) -> KnownApp {
    KnownApp {
        process,
        window_class: None,
        class,
    }
}

const APPS: &[KnownApp] = &[
    known("chrome", AppClass::Browser),
    known("msedge", AppClass::Browser),
    known("firefox", AppClass::Browser),
    known("brave", AppClass::Browser),
    known("opera", AppClass::Browser),
    known("vivaldi", AppClass::Browser),
    KnownApp {
        process: "explorer",
        // Explorer also owns the desktop and the taskbar. Only its folder
        // windows have files the user picked on purpose.
        window_class: Some("CabinetWClass"),
        class: AppClass::Files,
    },
    known("winword", AppClass::Word),
    known("excel", AppClass::Excel),
    known("powerpnt", AppClass::PowerPoint),
    known("ms-teams", AppClass::Meeting),
    known("teams", AppClass::Meeting),
    known("zoom", AppClass::Meeting),
];

/// What must be true before a kind of app gets its offers.
#[derive(Clone, Copy)]
enum When {
    Always,
    VideoPlaying,
    FilesSelected,
}

struct Rule {
    class: AppClass,
    when: When,
    offers: &'static [Offer],
}

const RULES: &[Rule] = &[
    Rule {
        class: AppClass::Browser,
        when: When::VideoPlaying,
        offers: &[Offer::SmallScreen],
    },
    Rule {
        class: AppClass::Files,
        when: When::FilesSelected,
        offers: &[Offer::Convert],
    },
    Rule {
        class: AppClass::Word,
        when: When::Always,
        offers: &[Offer::SaveAsPdf],
    },
    Rule {
        class: AppClass::Excel,
        when: When::Always,
        offers: &[Offer::SaveAsPdf],
    },
    Rule {
        class: AppClass::PowerPoint,
        when: When::Always,
        offers: &[Offer::SaveAsPdf],
    },
    Rule {
        class: AppClass::Meeting,
        when: When::Always,
        offers: &[Offer::MuteMicrophone, Offer::Mirror],
    },
];

/// What kind of app owns a window. Case does not matter.
pub fn classify(process: &str, window_class: &str) -> AppClass {
    let stem = app::stem(process);
    APPS.iter()
        .find(|known| {
            known.process.eq_ignore_ascii_case(stem)
                && known
                    .window_class
                    .is_none_or(|class| class.eq_ignore_ascii_case(window_class.trim()))
        })
        .map_or(AppClass::Other, |known| known.class)
}

const NOTHING: &[Offer] = &[];

/// What the notch can offer for the window in front, most fitting first.
/// Empty when nothing fits.
pub fn offers(foreground: &Foreground<'_>) -> &'static [Offer] {
    let class = classify(foreground.process, foreground.window_class);
    RULES
        .iter()
        .find(|rule| rule.class == class && rule.when.holds(foreground))
        .map_or(NOTHING, |rule| rule.offers)
}

impl When {
    fn holds(self, foreground: &Foreground<'_>) -> bool {
        match self {
            Self::Always => true,
            Self::VideoPlaying => foreground.video_playing,
            Self::FilesSelected => foreground.selected_files > 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::Lang;

    fn window<'a>(process: &'a str, window_class: &'a str) -> Foreground<'a> {
        Foreground {
            process,
            window_class,
            video_playing: false,
            selected_files: 0,
        }
    }

    #[test]
    fn each_kind_of_app_gets_its_offers() {
        let video = |process| Foreground {
            video_playing: true,
            ..window(process, "Chrome_WidgetWin_1")
        };
        let files = |count| Foreground {
            selected_files: count,
            ..window("explorer.exe", "CabinetWClass")
        };
        let pdf: &[Offer] = &[Offer::SaveAsPdf];
        let meeting: &[Offer] = &[Offer::MuteMicrophone, Offer::Mirror];
        let cases: &[(Foreground<'_>, &[Offer])] = &[
            (video("chrome.exe"), &[Offer::SmallScreen]),
            (video("msedge.exe"), &[Offer::SmallScreen]),
            (video("firefox.exe"), &[Offer::SmallScreen]),
            (window("chrome.exe", "Chrome_WidgetWin_1"), &[]),
            (files(1), &[Offer::Convert]),
            (files(12), &[Offer::Convert]),
            (files(0), &[]),
            (window("WINWORD.EXE", "OpusApp"), pdf),
            (window("EXCEL.EXE", "XLMAIN"), pdf),
            (window("POWERPNT.EXE", "PPTFrameClass"), pdf),
            (window("ms-teams.exe", "TeamsWebView"), meeting),
            (window("Zoom.exe", "ZPContentViewWndClass"), meeting),
            (window("notepad.exe", "Notepad"), &[]),
            (window("", ""), &[]),
        ];
        for (foreground, expected) in cases {
            assert_eq!(offers(foreground), *expected, "{foreground:?}");
        }
    }

    #[test]
    fn a_video_or_a_selection_only_counts_for_the_right_kind_of_app() {
        let everything = |process, window_class| Foreground {
            video_playing: true,
            selected_files: 3,
            ..window(process, window_class)
        };
        assert_eq!(
            offers(&everything("chrome.exe", "Chrome_WidgetWin_1")),
            [Offer::SmallScreen]
        );
        assert_eq!(
            offers(&everything("explorer.exe", "CabinetWClass")),
            [Offer::Convert]
        );
        assert!(offers(&everything("notepad.exe", "Notepad")).is_empty());
    }

    #[test]
    fn matching_ignores_case_folder_and_extension() {
        for process in [
            "chrome.exe",
            "CHROME.EXE",
            "Chrome",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "C:/apps/chrome.EXE",
        ] {
            assert_eq!(
                classify(process, "anything"),
                AppClass::Browser,
                "{process}"
            );
        }
        assert_eq!(classify("EXPLORER.EXE", "cabinetwclass"), AppClass::Files);
        // A longer name that merely starts the same is another program.
        assert_eq!(classify("chromedriver.exe", ""), AppClass::Other);
        assert_eq!(classify("teams-updater.exe", ""), AppClass::Other);
    }

    #[test]
    fn the_desktop_and_the_taskbar_are_not_folder_windows() {
        for window_class in ["Progman", "WorkerW", "Shell_TrayWnd", ""] {
            let foreground = Foreground {
                selected_files: 2,
                ..window("explorer.exe", window_class)
            };
            assert_eq!(classify("explorer.exe", window_class), AppClass::Other);
            assert!(offers(&foreground).is_empty(), "{window_class}");
        }
    }

    #[test]
    fn the_app_table_is_spelled_the_way_matching_expects() {
        for (index, known) in APPS.iter().enumerate() {
            let process = known.process;
            assert_eq!(app::key(process).as_deref(), Some(process), "{process}");
            assert_ne!(known.class, AppClass::Other, "{process}");
            let repeated = APPS[..index].iter().any(|earlier| {
                earlier.process == process && earlier.window_class == known.window_class
            });
            assert!(!repeated, "{process} is listed twice");
        }
    }

    #[test]
    fn every_kind_of_app_has_one_rule_and_every_offer_is_made() {
        for (index, rule) in RULES.iter().enumerate() {
            assert!(!rule.offers.is_empty());
            assert!(APPS.iter().any(|known| known.class == rule.class));
            let repeated = RULES[..index]
                .iter()
                .any(|earlier| earlier.class == rule.class);
            assert!(!repeated, "{:?} has two rules", rule.class);
        }
        for offer in Offer::ALL {
            assert!(RULES.iter().any(|rule| rule.offers.contains(&offer)));
            for lang in Lang::ALL {
                assert!(!offer.label().get(lang).is_empty());
            }
        }
    }
}
