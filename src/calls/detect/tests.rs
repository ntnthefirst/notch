use super::*;

pub(super) const TEAMS: &str = "MSTeams_8wekyb3d8bbwe";
const WHATSAPP: &str = "5319275A.WhatsAppDesktop_cv1g1ganwjh2r";
pub(super) const RECORDER: &str = "Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe";
const VOICE_TYPING: &str = "MicrosoftWindows.Client.CBS_cw5n1h2txyewy";
const CAMERA_APP: &str = "Microsoft.WindowsCamera_8wekyb3d8bbwe";
const ZOOM: &str = r"C:\Users\me\AppData\Roaming\Zoom\bin\Zoom.exe";
const DISCORD: &str = r"C:\Users\me\AppData\Local\Discord\app-1.0.9\Discord.exe";
pub(super) const CHROME: &str = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
pub(super) const MEET_TAB: &str = "Meet \u{2013} abc-defg-hij - Google Chrome";

fn app(name: &str) -> AppRef {
    if name.contains('\\') {
        AppRef::Program(name.to_owned())
    } else {
        AppRef::Packaged(name.to_owned())
    }
}

pub(super) fn record(device: Device, name: &str, started: u64, stopped: u64) -> Usage {
    Usage {
        device,
        app: app(name),
        started_unix_ms: started,
        stopped_unix_ms: stopped,
    }
}

/// The app has held the microphone since `started`.
pub(super) fn mic(name: &str, started: u64) -> Usage {
    record(Device::Microphone, name, started, 0)
}

/// The app has its camera on.
pub(super) fn cam(name: &str) -> Usage {
    record(Device::Webcam, name, 50, 0)
}

pub(super) fn window(id: isize, process: &str, title: &str) -> OpenWindow {
    OpenWindow {
        id: WindowId(id),
        process: process.to_owned(),
        title: title.to_owned(),
        class: "SomeClass".to_owned(),
    }
}

/// What a scenario should find: app, in a browser, since, camera, window.
pub(super) type Found = Option<(CallApp, bool, u64, bool, isize)>;

pub(super) fn found(call: Option<Call>) -> Found {
    call.map(|call| {
        (
            call.app,
            call.in_browser,
            call.since_unix_ms,
            call.camera_on,
            call.window.0,
        )
    })
}

struct Scenario {
    name: &'static str,
    usage: Vec<Usage>,
    windows: Vec<OpenWindow>,
    expected: Found,
}

fn teams() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "nothing is recorded",
            usage: vec![],
            windows: vec![window(1, "ms-teams.exe", "Chat | Microsoft Teams")],
            expected: None,
        },
        Scenario {
            name: "a Teams call without camera",
            usage: vec![mic(TEAMS, 1_000)],
            windows: vec![
                window(1, "explorer.exe", "Documents"),
                window(2, "ms-teams.exe", "Stand-up | Microsoft Teams"),
            ],
            expected: Some((CallApp::Teams, false, 1_000, false, 2)),
        },
        Scenario {
            name: "a Teams call with the camera on",
            usage: vec![mic(TEAMS, 1_000), cam(TEAMS)],
            windows: vec![window(2, "ms-teams.exe", "Stand-up | Microsoft Teams")],
            expected: Some((CallApp::Teams, false, 1_000, true, 2)),
        },
        Scenario {
            name: "the old Teams, installed as a plain program",
            usage: vec![mic(
                r"C:\Users\me\AppData\Local\Microsoft\Teams\current\Teams.exe",
                7,
            )],
            windows: vec![window(
                3,
                r"C:\Users\me\AppData\Local\Microsoft\Teams\current\Teams.exe",
                "Call",
            )],
            expected: Some((CallApp::Teams, false, 7, false, 3)),
        },
    ]
}

fn other_meeting_apps() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a Zoom meeting, whatever the case of the path",
            usage: vec![mic(&ZOOM.to_uppercase(), 2_000), cam(ZOOM)],
            windows: vec![window(4, "Zoom.exe", "Zoom Meeting")],
            expected: Some((CallApp::Zoom, false, 2_000, true, 4)),
        },
        Scenario {
            name: "a Discord voice channel",
            usage: vec![mic(DISCORD, 3_000)],
            windows: vec![window(5, "Discord.exe", "#general | Friends - Discord")],
            expected: Some((CallApp::Discord, false, 3_000, false, 5)),
        },
        Scenario {
            name: "a Slack huddle",
            usage: vec![mic(r"C:\Users\me\AppData\Local\slack\app-4.1\slack.exe", 9)],
            windows: vec![window(6, "slack.exe", "Huddle - Slack")],
            expected: Some((CallApp::Slack, false, 9, false, 6)),
        },
        Scenario {
            name: "a WhatsApp call in a window framed by Windows",
            usage: vec![mic(WHATSAPP, 4_000), cam(WHATSAPP)],
            windows: vec![
                window(7, "ApplicationFrameHost.exe", "Settings"),
                window(8, "ApplicationFrameHost.exe", "WhatsApp"),
            ],
            expected: Some((CallApp::WhatsApp, false, 4_000, true, 8)),
        },
        Scenario {
            name: "a Webex meeting held by its helper program",
            usage: vec![mic(r"C:\Program Files\Webex\CiscoCollabHost.exe", 11)],
            windows: vec![window(9, "Webex.exe", "Webex")],
            expected: Some((CallApp::Webex, false, 11, false, 9)),
        },
        Scenario {
            name: "a Skype call",
            usage: vec![mic("Microsoft.SkypeApp_kzf8qxf38zg5c", 12)],
            windows: vec![window(10, "Skype.exe", "Skype")],
            expected: Some((CallApp::Skype, false, 12, false, 10)),
        },
        Scenario {
            name: "a window with a title is preferred to return to",
            usage: vec![mic(ZOOM, 5)],
            windows: vec![
                window(11, "Zoom.exe", ""),
                window(12, "Zoom.exe", "Zoom Meeting"),
            ],
            expected: Some((CallApp::Zoom, false, 5, false, 12)),
        },
    ]
}

fn other_uses_of_the_microphone() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "voice typing",
            usage: vec![mic(VOICE_TYPING, 1_000)],
            windows: vec![
                window(1, "TextInputHost.exe", "Windows Input Experience"),
                window(2, "ms-teams.exe", "Chat | Microsoft Teams"),
            ],
            expected: None,
        },
        Scenario {
            name: "the sound recorder",
            usage: vec![mic(RECORDER, 1_000)],
            windows: vec![window(1, "ApplicationFrameHost.exe", "Sound Recorder")],
            expected: None,
        },
        Scenario {
            name: "a recording program next to an idle meeting app",
            usage: vec![
                mic(r"C:\Program Files\obs-studio\bin\64bit\obs64.exe", 1_000),
                cam(ZOOM),
            ],
            windows: vec![
                window(1, "obs64.exe", "OBS"),
                window(2, "Zoom.exe", "Zoom Workplace"),
            ],
            expected: None,
        },
    ]
}

fn nothing_to_show_for_it() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a meeting app that stopped using the microphone",
            usage: vec![record(Device::Microphone, TEAMS, 1_000, 9_000)],
            windows: vec![window(2, "ms-teams.exe", "Chat | Microsoft Teams")],
            expected: None,
        },
        Scenario {
            name: "a meeting app that never used the microphone",
            usage: vec![record(Device::Microphone, TEAMS, 0, 0)],
            windows: vec![window(2, "ms-teams.exe", "Chat | Microsoft Teams")],
            expected: None,
        },
        Scenario {
            name: "a record left open by a meeting app that is gone",
            usage: vec![mic(ZOOM, 1_000)],
            windows: vec![window(1, "explorer.exe", "Zoom downloads")],
            expected: None,
        },
        Scenario {
            name: "only the camera, as in a mirror before the meeting",
            usage: vec![cam(ZOOM)],
            windows: vec![window(4, "Zoom.exe", "Zoom Workplace")],
            expected: None,
        },
        Scenario {
            name: "dictating in a browser",
            usage: vec![mic(CHROME, 1_000)],
            windows: vec![window(
                1,
                "chrome.exe",
                "Notes - Google Docs - Google Chrome",
            )],
            expected: None,
        },
        Scenario {
            name: "a meeting page in another browser than the one listening",
            usage: vec![mic(CHROME, 1_000)],
            windows: vec![
                window(1, "chrome.exe", "Voice search - Google Chrome"),
                window(2, "msedge.exe", "Google Meet - Personal - Microsoft Edge"),
            ],
            expected: None,
        },
    ]
}

fn in_a_browser() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "Meet in Chrome",
            usage: vec![mic(CHROME, 1_000)],
            windows: vec![
                window(1, "chrome.exe", "Inbox - Google Chrome"),
                window(2, "chrome.exe", MEET_TAB),
            ],
            expected: Some((CallApp::Meet, true, 1_000, false, 2)),
        },
        Scenario {
            name: "Meet in Chrome with the camera on",
            usage: vec![mic(CHROME, 1_000), cam(CHROME)],
            windows: vec![window(2, "chrome.exe", MEET_TAB)],
            expected: Some((CallApp::Meet, true, 1_000, true, 2)),
        },
        Scenario {
            name: "Teams in Edge",
            usage: vec![mic(EDGE, 2_000)],
            windows: vec![window(
                3,
                "msedge.exe",
                "Stand-up | Microsoft Teams - Work - Microsoft Edge",
            )],
            expected: Some((CallApp::Teams, true, 2_000, false, 3)),
        },
        Scenario {
            name: "Zoom in the Store version of Firefox",
            usage: vec![mic("Mozilla.Firefox_n80bbvh6b1yt2", 3_000)],
            windows: vec![window(
                4,
                "firefox.exe",
                "Zoom Meeting \u{2014} Mozilla Firefox",
            )],
            expected: Some((CallApp::Zoom, true, 3_000, false, 4)),
        },
        Scenario {
            name: "Whereby in Brave",
            usage: vec![mic(r"C:\Program Files\BraveSoftware\brave.exe", 4_000)],
            windows: vec![window(5, "brave.exe", "team-room | Whereby - Brave")],
            expected: Some((CallApp::Whereby, true, 4_000, false, 5)),
        },
        Scenario {
            name: "the camera of another browser does not count",
            usage: vec![mic(CHROME, 1_000), cam(EDGE)],
            windows: vec![window(2, "chrome.exe", MEET_TAB)],
            expected: Some((CallApp::Meet, true, 1_000, false, 2)),
        },
    ]
}

fn several_at_once() -> Vec<Scenario> {
    let both = vec![
        window(1, "Discord.exe", "Discord"),
        window(2, "ms-teams.exe", "Stand-up | Microsoft Teams"),
    ];
    vec![
        Scenario {
            name: "the call that started last wins",
            usage: vec![mic(DISCORD, 1_000), mic(TEAMS, 5_000)],
            windows: both.clone(),
            expected: Some((CallApp::Teams, false, 5_000, false, 2)),
        },
        Scenario {
            name: "whatever the order of the records",
            usage: vec![mic(DISCORD, 5_000), mic(TEAMS, 1_000)],
            windows: both.clone(),
            expected: Some((CallApp::Discord, false, 5_000, false, 1)),
        },
        Scenario {
            name: "a recorder that started later does not hide the call",
            usage: vec![mic(TEAMS, 1_000), mic(RECORDER, 9_000)],
            windows: both.clone(),
            expected: Some((CallApp::Teams, false, 1_000, false, 2)),
        },
        Scenario {
            name: "the camera of another app is not the camera of the call",
            usage: vec![mic(TEAMS, 1_000), cam(CAMERA_APP), cam(DISCORD)],
            windows: both,
            expected: Some((CallApp::Teams, false, 1_000, false, 2)),
        },
    ]
}

#[test]
fn every_scenario_is_judged_right() {
    let scenarios = [
        teams(),
        other_meeting_apps(),
        other_uses_of_the_microphone(),
        nothing_to_show_for_it(),
        in_a_browser(),
        several_at_once(),
    ];
    for scenario in scenarios.into_iter().flatten() {
        let call = detect(&scenario.usage, &scenario.windows);
        assert_eq!(found(call), scenario.expected, "{}", scenario.name);
    }
}
