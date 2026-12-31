//! The apps and services people call with, and how to recognise them.
//!
//! Two tables hold everything. [`INSTALLED`] lists the meeting apps that
//! run as a program of their own, [`SERVICES`] the ones that run in a
//! browser and can only be told apart by the title of their tab. A new app
//! is one more row.

use super::usage::AppRef;
use super::window::{OpenWindow, WindowId};
use crate::smart::app;
use crate::smart::context::{self, AppClass};

/// An app or a service a call can be held in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallApp {
    Teams,
    Zoom,
    Slack,
    Discord,
    WhatsApp,
    Webex,
    Skype,
    Meet,
    Whereby,
}

impl CallApp {
    /// The name people know it by. A brand name, so the same in every
    /// language.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Teams => "Teams",
            Self::Zoom => "Zoom",
            Self::Slack => "Slack",
            Self::Discord => "Discord",
            Self::WhatsApp => "WhatsApp",
            Self::Webex => "Webex",
            Self::Skype => "Skype",
            Self::Meet => "Meet",
            Self::Whereby => "Whereby",
        }
    }

    /// The meeting app that runs as this program.
    pub fn of_program(process: &str) -> Option<Self> {
        let program = app::key(process)?;
        let runs = |known: &&Installed| known.programs.contains(&program.as_str());
        INSTALLED.iter().find(runs).map(|known| known.app)
    }
}

/// A meeting app that runs as a program of its own.
struct Installed {
    app: CallApp,
    /// The programs that use the devices or own the windows: file names,
    /// lowercase, without `.exe`.
    programs: &'static [&'static str],
    /// How the package family name of its Store version starts, lowercase.
    families: &'static [&'static str],
    /// What its title holds when Windows shows the app inside a frame that
    /// belongs to another program.
    framed_as: Option<&'static str>,
}

const INSTALLED: &[Installed] = &[
    Installed {
        app: CallApp::Teams,
        programs: &["ms-teams", "msteams", "teams"],
        families: &["msteams_", "microsoftteams_"],
        framed_as: None,
    },
    Installed {
        app: CallApp::Zoom,
        programs: &["zoom"],
        families: &[],
        framed_as: None,
    },
    Installed {
        app: CallApp::Slack,
        programs: &["slack"],
        families: &["91750d7e.slack_"],
        framed_as: None,
    },
    Installed {
        app: CallApp::Discord,
        programs: &["discord", "discordptb", "discordcanary"],
        families: &[],
        framed_as: None,
    },
    Installed {
        app: CallApp::WhatsApp,
        programs: &["whatsapp", "whatsapp.root"],
        families: &["5319275a.whatsappdesktop_"],
        framed_as: Some("whatsapp"),
    },
    Installed {
        app: CallApp::Webex,
        // The meeting runs in a helper program, the window may belong to
        // the main one.
        programs: &["webex", "webexhost", "ciscocollabhost", "atmgr", "webexmta"],
        families: &[],
        framed_as: None,
    },
    Installed {
        app: CallApp::Skype,
        programs: &["skype", "skypeapp"],
        families: &["microsoft.skypeapp_"],
        framed_as: Some("skype"),
    },
];

/// The program whose windows frame the apps that cannot own a top-level
/// window themselves.
const FRAME_HOST: &str = "applicationframehost";

/// Browsers that come as a package: how the family name starts, and the
/// program that owns the windows.
const BROWSER_FAMILIES: &[(&str, &str)] = &[("mozilla.firefox_", "firefox")];

/// The words in a tab title that give a meeting service away, lowercase.
/// They count only as whole words: `zoom` is not found in `zoomed`.
const SERVICES: &[(CallApp, &[&str])] = &[
    (
        CallApp::Meet,
        // A call is titled "Meet", a dash, and its code or name.
        &["google meet", "meet -", "meet \u{2013}", "meet \u{2014}"],
    ),
    (CallApp::Teams, &["microsoft teams"]),
    (CallApp::Zoom, &["zoom"]),
    (CallApp::Whereby, &["whereby"]),
];

/// Who holds a device, when that can mean a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    Installed(CallApp),
    /// A browser, by the lowercase name of its program.
    Browser(String),
}

impl Owner {
    /// `None` for anything that is not a meeting app or a browser: a
    /// recorder or a voice typing tool never makes a call.
    pub(super) fn of(app: &AppRef) -> Option<Self> {
        match app {
            AppRef::Packaged(family) => {
                let family = family.trim().to_lowercase();
                let starts = |start: &&str| family.starts_with(*start);
                let installed = INSTALLED
                    .iter()
                    .find(|known| known.families.iter().any(starts))
                    .map(|known| Self::Installed(known.app));
                installed.or_else(|| {
                    BROWSER_FAMILIES
                        .iter()
                        .find(|(start, _)| family.starts_with(start))
                        .map(|(_, program)| Self::Browser((*program).to_owned()))
                })
            }
            AppRef::Program(path) => {
                let program = app::key(path)?;
                let installed = CallApp::of_program(&program).map(Self::Installed);
                let browser = context::classify(&program, "") == AppClass::Browser;
                installed.or_else(|| browser.then_some(Self::Browser(program)))
            }
        }
    }

    pub(super) const fn is_browser(&self) -> bool {
        matches!(self, Self::Browser(_))
    }

    /// Whether the window belongs to this app.
    pub(super) fn owns(&self, window: &OpenWindow) -> bool {
        let Some(program) = app::key(&window.process) else {
            return false;
        };
        match self {
            Self::Browser(browser) => program == *browser,
            Self::Installed(app) => INSTALLED
                .iter()
                .filter(|known| known.app == *app)
                .any(|known| known.shows(&program, &window.title)),
        }
    }

    /// The call this owner is in, going by its windows: the app or the
    /// service, and the window to return to. Windows come in front to back
    /// order, so the first one that fits is the one last used.
    pub(super) fn call_in(&self, windows: &[OpenWindow]) -> Option<(CallApp, WindowId)> {
        let mut own = windows.iter().filter(|window| self.owns(window));
        match self {
            Self::Installed(app) => {
                let titled = own.clone().find(|window| !window.title.trim().is_empty());
                titled
                    .or_else(|| own.next())
                    .map(|window| (*app, window.id))
            }
            Self::Browser(_) => {
                own.find_map(|window| Some((service_in(&window.title)?, window.id)))
            }
        }
    }
}

impl Installed {
    fn shows(&self, program: &str, title: &str) -> bool {
        self.programs.contains(&program)
            || (program == FRAME_HOST
                && self
                    .framed_as
                    .is_some_and(|name| holds_words(&title.to_lowercase(), name)))
    }
}

/// The meeting service a browser tab with this title shows.
pub(super) fn service_in(title: &str) -> Option<CallApp> {
    let title = title.to_lowercase();
    SERVICES
        .iter()
        .find(|(_, hints)| hints.iter().any(|words| holds_words(&title, words)))
        .map(|(service, _)| *service)
}

/// Whether `words` stand in `text` on their own, not as part of a longer
/// word.
fn holds_words(text: &str, words: &str) -> bool {
    let ends_in_letter = words.chars().next_back().is_some_and(char::is_alphanumeric);
    text.match_indices(words).any(|(start, found)| {
        let before = text[..start].chars().next_back();
        let after = text[start + found.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric)
            && !(ends_in_letter && after.is_some_and(char::is_alphanumeric))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_titles_give_the_service_away() {
        let cases = [
            (
                "Meet \u{2013} abc-defg-hij - Google Chrome",
                Some(CallApp::Meet),
            ),
            (
                "Meet - Weekly sync \u{2014} Mozilla Firefox",
                Some(CallApp::Meet),
            ),
            (
                "(2) Meet \u{2013} abc-defg-hij - Brave",
                Some(CallApp::Meet),
            ),
            (
                "Google Meet - Personal - Microsoft Edge",
                Some(CallApp::Meet),
            ),
            (
                "Stand-up | Microsoft Teams - Google Chrome",
                Some(CallApp::Teams),
            ),
            ("MICROSOFT TEAMS", Some(CallApp::Teams)),
            ("Zoom Meeting - Google Chrome", Some(CallApp::Zoom)),
            (
                "Launch Meeting - Zoom \u{2014} Mozilla Firefox",
                Some(CallApp::Zoom),
            ),
            ("Whereby - Google Chrome", Some(CallApp::Whereby)),
            ("team-room | Whereby - Vivaldi", Some(CallApp::Whereby)),
            // Words that only look like a service.
            ("Zoomed in photos - Google Chrome", None),
            ("Bezoomd - Google Chrome", None),
            ("Meet the team - Google Chrome", None),
            ("Meetup - Google Chrome", None),
            ("Parliament meet-and-greet - Google Chrome", None),
            ("Teams of five - Google Chrome", None),
            ("Document - Google Docs - Google Chrome", None),
            ("", None),
        ];
        for (title, expected) in cases {
            assert_eq!(service_in(title), expected, "{title:?}");
        }
    }

    #[test]
    fn only_meeting_apps_and_browsers_can_be_in_a_call() {
        let program = |path: &str| Owner::of(&AppRef::Program(path.to_owned()));
        let packaged = |family: &str| Owner::of(&AppRef::Packaged(family.to_owned()));
        let installed = |app| Some(Owner::Installed(app));
        let browser = |name: &str| Some(Owner::Browser(name.to_owned()));

        assert_eq!(packaged("MSTeams_8wekyb3d8bbwe"), installed(CallApp::Teams));
        assert_eq!(
            packaged("5319275A.WhatsAppDesktop_cv1g1ganwjh2r"),
            installed(CallApp::WhatsApp)
        );
        assert_eq!(
            packaged("91750D7E.Slack_8she8kybcnzg4"),
            installed(CallApp::Slack)
        );
        assert_eq!(
            packaged("Microsoft.SkypeApp_kzf8qxf38zg5c"),
            installed(CallApp::Skype)
        );
        assert_eq!(
            packaged("Mozilla.Firefox_n80bbvh6b1yt2"),
            browser("firefox")
        );
        assert_eq!(
            program(r"C:\Users\me\AppData\Roaming\Zoom\bin\Zoom.exe"),
            installed(CallApp::Zoom)
        );
        assert_eq!(
            program(r"C:\Users\me\AppData\Local\Discord\app-1.0\DISCORD.EXE"),
            installed(CallApp::Discord)
        );
        assert_eq!(
            program(r"C:\Program Files\Webex\CiscoCollabHost.exe"),
            installed(CallApp::Webex)
        );
        assert_eq!(
            program(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            browser("chrome")
        );
        assert_eq!(program(r"C:\Edge\msedge.exe"), browser("msedge"));

        // Recorders, voice typing and everything else.
        assert_eq!(
            packaged("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe"),
            None
        );
        assert_eq!(packaged("MicrosoftWindows.Client.CBS_cw5n1h2txyewy"), None);
        assert_eq!(packaged("MSTeamsButNot"), None);
        assert_eq!(program(r"C:\Program Files\Audacity\Audacity.exe"), None);
        assert_eq!(program(r"C:\Program Files\obs-studio\bin\obs64.exe"), None);
        assert_eq!(program(r"C:\Tools\zoomit.exe"), None);
        assert_eq!(program(""), None);
    }

    #[test]
    fn every_app_has_a_name() {
        for known in INSTALLED {
            assert!(!known.app.name().is_empty());
            assert!(!known.programs.is_empty());
        }
        for (service, hints) in SERVICES {
            assert!(!service.name().is_empty());
            assert!(!hints.is_empty());
        }
    }
}
