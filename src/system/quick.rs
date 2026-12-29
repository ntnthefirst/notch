//! Quick actions for the app in front: the few things the panel can do
//! right now for the window the user is working in.
//!
//! Plain data. [`TABLE`] maps a kind of app, as [`context::classify`]
//! tells them apart, to its actions; a new action for an app is one more
//! entry. Every action is something another part of the notch really
//! does: the small screen of the media page, the tray's keep, the
//! conversions, and the microphone mute and camera mirror of the calls
//! page. Nothing happens here: the host carries an action out on a click.
//!
//! Unlike an offer of the smart layer, which appears by itself for a
//! moment, a quick action stays on the page while its app is in front. One
//! that cannot be done yet is listed with the reason, so the page does not
//! jump when a video starts or a file is selected.

use crate::smart::context::{self, AppClass, Foreground, Offer};
use crate::strings::Text;

/// Heading above the quick actions.
pub const TITLE: Text = Text::QuickTitle;
/// Shown when the app in front has no quick actions.
pub const NONE: Text = Text::QuickNone;

/// Something the panel can do for the app in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Show the playing video as a small screen in the notch.
    SmallScreen,
    /// Put the selected files in the tray.
    KeepSelection,
    /// Convert the selected files.
    ConvertSelection,
    /// Save the open document as a PDF, beside the original.
    SaveAsPdf,
    /// Mute the microphone for every app, or unmute it.
    MuteMicrophone,
    /// Check the camera picture before joining.
    Mirror,
}

impl Action {
    pub const ALL: [Self; 6] = [
        Self::SmallScreen,
        Self::KeepSelection,
        Self::ConvertSelection,
        Self::SaveAsPdf,
        Self::MuteMicrophone,
        Self::Mirror,
    ];

    /// The words on the button.
    pub const fn label(self) -> Text {
        match self {
            Self::SmallScreen => Text::OfferSmallScreen,
            Self::KeepSelection => Text::DownloadKeep,
            Self::ConvertSelection => Text::OfferConvert,
            Self::SaveAsPdf => Text::OfferPdf,
            Self::MuteMicrophone => Text::OfferMute,
            Self::Mirror => Text::OfferMirror,
        }
    }

    /// The offer of the smart layer that does the same thing, so the host
    /// carries both out with one piece of code. Keeping files is only
    /// ever asked for, never offered.
    pub const fn offer(self) -> Option<Offer> {
        match self {
            Self::SmallScreen => Some(Offer::SmallScreen),
            Self::KeepSelection => None,
            Self::ConvertSelection => Some(Offer::Convert),
            Self::SaveAsPdf => Some(Offer::SaveAsPdf),
            Self::MuteMicrophone => Some(Offer::MuteMicrophone),
            Self::Mirror => Some(Offer::Mirror),
        }
    }
}

/// What must be there before an action can be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    Nothing,
    VideoPlaying,
    FilesSelected,
}

impl Needs {
    /// The sentence that says what is missing, or `None` when nothing is.
    fn missing(self, foreground: &Foreground<'_>) -> Option<Text> {
        match self {
            Self::Nothing => None,
            Self::VideoPlaying => (!foreground.video_playing).then_some(Text::QuickNeedsVideo),
            Self::FilesSelected => {
                (foreground.selected_files == 0).then_some(Text::QuickNeedsFiles)
            }
        }
    }
}

/// The actions of one kind of app, in the order the page shows them.
struct Entry {
    class: AppClass,
    actions: &'static [(Action, Needs)],
}

const OFFICE: &[(Action, Needs)] = &[(Action::SaveAsPdf, Needs::Nothing)];

const TABLE: &[Entry] = &[
    Entry {
        class: AppClass::Browser,
        actions: &[(Action::SmallScreen, Needs::VideoPlaying)],
    },
    Entry {
        class: AppClass::Files,
        actions: &[
            (Action::KeepSelection, Needs::FilesSelected),
            (Action::ConvertSelection, Needs::FilesSelected),
        ],
    },
    Entry {
        class: AppClass::Word,
        actions: OFFICE,
    },
    Entry {
        class: AppClass::Excel,
        actions: OFFICE,
    },
    Entry {
        class: AppClass::PowerPoint,
        actions: OFFICE,
    },
    Entry {
        class: AppClass::Meeting,
        actions: &[
            (Action::MuteMicrophone, Needs::Nothing),
            (Action::Mirror, Needs::Nothing),
        ],
    },
];

/// One quick action as the page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quick {
    pub action: Action,
    /// Why it cannot be done right now, as one sentence for under the
    /// disabled button. `None` when it can.
    pub blocked: Option<Text>,
}

impl Quick {
    pub const fn is_ready(&self) -> bool {
        self.blocked.is_none()
    }
}

/// The quick actions for the window in front, in the order to show them.
/// Empty for an app the notch has nothing to do for.
pub fn actions(foreground: &Foreground<'_>) -> Vec<Quick> {
    let class = context::classify(foreground.process, foreground.window_class);
    let Some(entry) = TABLE.iter().find(|entry| entry.class == class) else {
        return Vec::new();
    };
    entry
        .actions
        .iter()
        .map(|&(action, needs)| Quick {
            action,
            blocked: needs.missing(foreground),
        })
        .collect()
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

    fn ready(action: Action) -> Quick {
        Quick {
            action,
            blocked: None,
        }
    }

    fn blocked(action: Action, reason: Text) -> Quick {
        Quick {
            action,
            blocked: Some(reason),
        }
    }

    #[test]
    fn a_browser_gets_the_small_screen_once_a_video_plays() {
        let quiet = window("chrome.exe", "Chrome_WidgetWin_1");
        assert_eq!(
            actions(&quiet),
            [blocked(Action::SmallScreen, Text::QuickNeedsVideo)]
        );
        let playing = Foreground {
            video_playing: true,
            ..quiet
        };
        assert_eq!(actions(&playing), [ready(Action::SmallScreen)]);
        assert!(actions(&playing)[0].is_ready());
        assert!(!actions(&quiet)[0].is_ready());
    }

    #[test]
    fn explorer_keeps_or_converts_what_is_selected() {
        let nothing = window("explorer.exe", "CabinetWClass");
        assert_eq!(
            actions(&nothing),
            [
                blocked(Action::KeepSelection, Text::QuickNeedsFiles),
                blocked(Action::ConvertSelection, Text::QuickNeedsFiles),
            ]
        );
        let three = Foreground {
            selected_files: 3,
            ..nothing
        };
        assert_eq!(
            actions(&three),
            [
                ready(Action::KeepSelection),
                ready(Action::ConvertSelection)
            ]
        );
    }

    #[test]
    fn office_documents_can_be_saved_as_pdf() {
        for (process, window_class) in [
            ("WINWORD.EXE", "OpusApp"),
            ("EXCEL.EXE", "XLMAIN"),
            ("POWERPNT.EXE", "PPTFrameClass"),
        ] {
            let foreground = window(process, window_class);
            assert_eq!(
                actions(&foreground),
                [ready(Action::SaveAsPdf)],
                "{process}"
            );
        }
    }

    #[test]
    fn a_meeting_app_gets_mute_and_mirror() {
        for process in ["ms-teams.exe", "Zoom.exe"] {
            assert_eq!(
                actions(&window(process, "")),
                [ready(Action::MuteMicrophone), ready(Action::Mirror)],
                "{process}"
            );
        }
    }

    #[test]
    fn other_apps_and_the_desktop_get_nothing() {
        let everything = |process, window_class| Foreground {
            video_playing: true,
            selected_files: 5,
            ..window(process, window_class)
        };
        assert!(actions(&everything("notepad.exe", "Notepad")).is_empty());
        assert!(actions(&everything("explorer.exe", "Progman")).is_empty());
        assert!(actions(&everything("explorer.exe", "Shell_TrayWnd")).is_empty());
        assert!(actions(&everything("", "")).is_empty());
    }

    #[test]
    fn a_video_or_a_selection_only_counts_for_its_own_kind_of_app() {
        let browser = Foreground {
            selected_files: 4,
            ..window("msedge.exe", "Chrome_WidgetWin_1")
        };
        assert_eq!(
            actions(&browser),
            [blocked(Action::SmallScreen, Text::QuickNeedsVideo)]
        );
        let explorer = Foreground {
            video_playing: true,
            ..window("explorer.exe", "CabinetWClass")
        };
        assert!(actions(&explorer).iter().all(|quick| !quick.is_ready()));
    }

    #[test]
    fn the_table_has_one_entry_per_kind_of_app_and_uses_every_action() {
        for (index, entry) in TABLE.iter().enumerate() {
            assert_ne!(entry.class, AppClass::Other);
            assert!(!entry.actions.is_empty(), "{:?}", entry.class);
            let repeated = TABLE[..index]
                .iter()
                .any(|earlier| earlier.class == entry.class);
            assert!(!repeated, "{:?} is listed twice", entry.class);
            for (at, (action, _)) in entry.actions.iter().enumerate() {
                let twice = entry.actions[..at]
                    .iter()
                    .any(|(earlier, _)| earlier == action);
                assert!(!twice, "{action:?} twice for {:?}", entry.class);
            }
        }
        for action in Action::ALL {
            let used = TABLE
                .iter()
                .any(|entry| entry.actions.iter().any(|(listed, _)| *listed == action));
            assert!(used, "{action:?} is in no entry");
        }
    }

    #[test]
    fn every_action_and_every_reason_has_words() {
        let reasons = [Text::QuickNeedsVideo, Text::QuickNeedsFiles, TITLE, NONE];
        for lang in Lang::ALL {
            for action in Action::ALL {
                assert!(!action.label().get(lang).is_empty());
            }
            for text in reasons {
                assert!(!text.get(lang).is_empty());
            }
        }
        // Two buttons side by side must not read the same.
        for lang in Lang::ALL {
            for (at, action) in Action::ALL.iter().enumerate() {
                for earlier in &Action::ALL[..at] {
                    assert_ne!(action.label().get(lang), earlier.label().get(lang));
                }
            }
        }
    }

    #[test]
    fn whatever_the_smart_layer_offers_is_a_quick_action_that_is_ready() {
        let processes = [
            ("chrome.exe", "Chrome_WidgetWin_1"),
            ("explorer.exe", "CabinetWClass"),
            ("explorer.exe", "Progman"),
            ("winword.exe", "OpusApp"),
            ("excel.exe", "XLMAIN"),
            ("powerpnt.exe", "PPTFrameClass"),
            ("ms-teams.exe", "TeamsWebView"),
            ("zoom.exe", ""),
            ("notepad.exe", "Notepad"),
        ];
        for (process, window_class) in processes {
            for (video_playing, selected_files) in [(false, 0), (true, 0), (false, 2), (true, 2)] {
                let foreground = Foreground {
                    process,
                    window_class,
                    video_playing,
                    selected_files,
                };
                let ready: Vec<Offer> = actions(&foreground)
                    .iter()
                    .filter(|quick| quick.is_ready())
                    .filter_map(|quick| quick.action.offer())
                    .collect();
                assert_eq!(ready, context::offers(&foreground), "{foreground:?}");
            }
        }
    }
}
