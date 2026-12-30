//! A call: the microphone and the camera in use by a meeting app, as the
//! records of Windows say it, and the picture the mirror shows.

use super::pictures::camera;
use super::{Content, Moment, State, Words};
use crate::calls::{AppRef, Call, Device, OpenWindow, Usage, WindowId, detect};
use crate::platform::bitmap::Pixels;
use crate::strings::Lang;
use crate::theme::sample::{CAMERA_HEIGHT, CAMERA_WIDTH};

/// A call is there or it is not: nothing loads and nothing fails.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Busy];

/// How long the calls have been going on, in minutes: one that was just
/// joined, and one that got out of hand.
const JUST_JOINED: u64 = 1;
const LONG: u64 = 107;

const ZOOM: &str = r"C:\Program Files\Zoom\bin\Zoom.exe";
const BROWSER: &str = r"C:\Program Files\Mozilla Firefox\firefox.exe";
const WINDOW_CLASS: &str = "MozillaWindowClass";

/// The window of the meeting in the app.
const MEETING: Words = Words::new(
    "Overleg oplevering Zeewind - Zoom",
    "Zeewind delivery meeting - Zoom",
);
/// The tab of a meeting in a browser, with a name that does not fit.
const TAB: Words = Words::new(
    "Meet - Kwartaaloverleg met alle teams, de klankbordgroep en iedereen die \
     verder nog wil aanschuiven",
    "Meet - Quarterly review with all teams, the sounding board and everyone \
     else who would like to join",
);
/// What else is open on a busy day.
const OTHER_WINDOWS: [(&str, Words); 5] = [
    ("explorer.exe", Words::new("Downloads", "Downloads")),
    (
        "WINWORD.EXE",
        Words::new("Verslag kwartaal 3 - Word", "Report quarter 3 - Word"),
    ),
    ("Code.exe", Words::same("zeewind-app - Visual Studio Code")),
    (
        "EXCEL.EXE",
        Words::new("Begroting 2027 - Excel", "Budget 2027 - Excel"),
    ),
    (
        "notepad.exe",
        Words::new("boodschappen - Kladblok", "groceries - Notepad"),
    ),
];

pub struct Sample {
    /// What Windows recorded about the microphone and the camera.
    pub usage: Vec<Usage>,
    pub windows: Vec<OpenWindow>,
    /// The call the records add up to.
    pub call: Option<Call>,
    /// What the camera shows, for the mirror.
    pub camera: Option<Pixels>,
}

impl Sample {
    pub fn now_ms(&self) -> u64 {
        Moment::unix_ms()
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let titles = self.windows.iter().map(|window| window.title.clone());
        let app = self.call.iter().map(|call| call.app.name().to_owned());
        titles.chain(app).collect()
    }

    fn pictures(&self) -> Vec<&Pixels> {
        self.camera.iter().collect()
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let (program, title, minutes, camera_on) = match state {
        State::Full => (ZOOM, MEETING, JUST_JOINED, true),
        State::Busy => (BROWSER, TAB, LONG, false),
        State::Empty => return Some(quiet()),
        State::Waiting | State::Failing => return None,
    };
    let holds = |device: Device| Usage {
        device,
        app: AppRef::Program(program.to_owned()),
        started_unix_ms: Moment::minutes_ago(minutes),
        stopped_unix_ms: 0,
    };
    let mut usage = vec![holds(Device::Microphone)];
    if camera_on {
        usage.push(holds(Device::Webcam));
    }
    let mut windows = vec![window(1, program, title.get(lang))];
    if state == State::Busy {
        let others = OTHER_WINDOWS.iter().zip(2..);
        windows.extend(others.map(|((process, title), id)| window(id, process, title.get(lang))));
    }
    let call = detect(&usage, &windows)?;
    let camera = if camera_on {
        Some(camera(CAMERA_WIDTH, CAMERA_HEIGHT)?)
    } else {
        None
    };
    Some(Sample {
        usage,
        windows,
        call: Some(call),
        camera,
    })
}

/// A PC on which nobody is in a call.
fn quiet() -> Sample {
    Sample {
        usage: Vec::new(),
        windows: Vec::new(),
        call: None,
        camera: None,
    }
}

fn window(id: isize, process: &str, title: &str) -> OpenWindow {
    OpenWindow {
        id: WindowId(id),
        process: process.to_owned(),
        title: title.to_owned(),
        class: WINDOW_CLASS.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calls::CallApp;

    #[test]
    fn a_call_in_the_app_has_its_camera_on() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let call = sample.call.as_ref().unwrap();
            assert_eq!(call.app, CallApp::Zoom);
            assert!(call.camera_on && !call.in_browser);
            assert_eq!(sample.now_ms() - call.since_unix_ms, 60_000);
            let camera = sample.camera.as_ref().unwrap();
            assert_eq!(
                (camera.width(), camera.height()),
                (CAMERA_WIDTH, CAMERA_HEIGHT)
            );
        }
    }

    #[test]
    fn a_long_call_in_a_browser_has_no_camera() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            let call = sample.call.as_ref().unwrap();
            assert_eq!(call.app, CallApp::Meet);
            assert!(call.in_browser && !call.camera_on);
            assert_eq!(call.window, WindowId(1));
            assert!(sample.camera.is_none());
            assert_eq!(sample.windows.len(), 1 + OTHER_WINDOWS.len());
        }
    }

    #[test]
    fn without_a_call_there_is_nothing() {
        let sample = sample(State::Empty, Lang::Nl).unwrap();
        assert!(sample.call.is_none() && sample.texts().is_empty());
    }
}
