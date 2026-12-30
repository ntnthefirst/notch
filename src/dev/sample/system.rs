//! The system page: the battery, the brightness of every screen, the
//! launcher and the quick actions for the window in front.

use super::{Content, State, Words};
use crate::smart::context::Foreground;
use crate::strings::Lang;
use crate::system::battery::{Power, Reading};
use crate::system::brightness::{Kind, Percent, Refusal, Screen, Title};
use crate::system::launcher::{self, App, Catalog, Hit};
use crate::system::quick::{self, Quick};

/// Nothing on this page loads slowly enough to be seen waiting.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Failing, State::Busy];

/// How many apps the launcher knows on a PC with a lot installed.
pub const BUSY_APPS: usize = 60;

const SECONDS_PER_MINUTE: u32 = 60;
/// The battery flags of Windows: charging, and no battery at all.
const CHARGING: u8 = 8;
const NO_BATTERY: u8 = 128;
/// What Windows reports when it does not know how long the battery lasts.
const UNKNOWN_TIME: u32 = u32::MAX;

const fn reading(plugged_in: bool, flag: u8, percent: u8, saver: bool, minutes: u32) -> Reading {
    Reading {
        ac_line: plugged_in as u8,
        battery_flag: flag,
        percent,
        status_flag: saver as u8,
        seconds_left: minutes.saturating_mul(SECONDS_PER_MINUTE),
    }
}

/// A laptop away from its charger with half a day left.
const ON_BATTERY: Reading = reading(false, 0, 64, false, 192);
/// Nearly empty, with battery saver on.
const NEARLY_EMPTY: Reading = reading(false, 0, 4, true, 9);
const CHARGING_FULL: Reading =
    reading(true, CHARGING, 97, false, UNKNOWN_TIME / SECONDS_PER_MINUTE);
const DESKTOP: Reading = reading(
    true,
    NO_BATTERY,
    100,
    false,
    UNKNOWN_TIME / SECONDS_PER_MINUTE,
);

/// The apps every PC has, by the names Windows gives them.
const APPS: [Words; 14] = [
    Words::new("Agenda", "Calendar"),
    Words::new("Camera", "Camera"),
    Words::new("Foto's", "Photos"),
    Words::new("Instellingen", "Settings"),
    Words::new("Kaarten", "Maps"),
    Words::new("Kladblok", "Notepad"),
    Words::new("Klok", "Clock"),
    Words::new("Knipprogramma", "Snipping Tool"),
    Words::new("Paint", "Paint"),
    Words::new("Plaknotities", "Sticky Notes"),
    Words::new("Rekenmachine", "Calculator"),
    Words::new("Terminal", "Terminal"),
    Words::new("Verkenner", "File Explorer"),
    Words::new("Weer", "Weather"),
];
/// What is typed into the launcher: the start of a few of those names.
const TYPED: Words = Words::new("kl", "ca");
/// Typed on a PC where no app has that name.
const TYPED_IN_VAIN: Words = Words::same("qzx");
/// Tools with a name that does not fit, for a PC with a lot installed.
const TOOL: Words = Words::new(
    "Hulpprogramma voor het bijwerken van de stuurprogramma's van randapparatuur",
    "Utility for updating the drivers of peripheral devices",
);
/// How often the launcher's favourite was started lately.
const FAVOURITE_LAUNCHES: u32 = 12;

const BROWSER: Foreground<'static> = Foreground {
    process: "msedge.exe",
    window_class: "Chrome_WidgetWin_1",
    video_playing: true,
    selected_files: 0,
};
const EXPLORER: Foreground<'static> = Foreground {
    process: "explorer.exe",
    window_class: "CabinetWClass",
    video_playing: false,
    selected_files: 0,
};
const DESKTOP_SHELL: Foreground<'static> = Foreground {
    process: "explorer.exe",
    window_class: "Progman",
    video_playing: false,
    selected_files: 0,
};
/// How many files are selected in Explorer on a busy day.
const SELECTED: usize = 37;

pub struct Sample {
    pub power: Power,
    /// Every screen, with its brightness or why it cannot be set.
    pub screens: Vec<Screen>,
    /// The installed apps. `None` when listing them failed.
    pub catalog: Option<Catalog>,
    /// What is typed into the launcher.
    pub typed: &'static str,
    /// The window in front, which the quick actions are for.
    pub front: Foreground<'static>,
    lang: Lang,
}

impl Sample {
    /// The apps that fit what is typed, best first.
    pub fn hits(&self) -> Vec<Hit<'_>> {
        let favourite = APPS[APPS.len() - 1].get(self.lang);
        let launches = |id: &str| {
            if id.ends_with(favourite) {
                FAVOURITE_LAUNCHES
            } else {
                0
            }
        };
        let catalog = self.catalog.iter();
        catalog
            .flat_map(|catalog| catalog.search(self.typed, launches))
            .collect()
    }

    /// The quick actions for the window in front.
    pub fn quick(&self) -> Vec<Quick> {
        quick::actions(&self.front)
    }

    /// What the launcher says instead of a list, when it has none.
    pub fn launcher_note(&self) -> Option<&'static str> {
        let note = match &self.catalog {
            None => launcher::LIST_FAILED,
            Some(_) if self.typed.is_empty() => launcher::HINT,
            Some(_) if self.hits().is_empty() => launcher::NOTHING_FOUND,
            Some(_) => return None,
        };
        Some(note.get(self.lang))
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let lang = self.lang;
        let mut texts: Vec<String> = Vec::new();
        let battery = self.power.battery.iter().map(|battery| battery.label());
        texts.extend(battery.map(|label| label.get(lang).to_owned()));
        for screen in &self.screens {
            texts.push(match screen.title() {
                Title::Name(name) => name.to_owned(),
                Title::Text(text) => text.get(lang).to_owned(),
            });
            let refusal = screen.brightness.as_ref().err();
            texts.extend(refusal.map(|refusal| refusal.text().get(lang).to_owned()));
        }
        let apps = self.catalog.iter().flat_map(Catalog::apps);
        texts.extend(apps.map(|app| app.name.clone()));
        texts.extend(self.launcher_note().map(str::to_owned));
        for quick in self.quick() {
            texts.push(quick.action.label().get(lang).to_owned());
            texts.extend(quick.blocked.map(|why| why.get(lang).to_owned()));
        }
        texts
    }
}

/// A screen as it is written down here: what it is, the name it reports,
/// and its brightness in percent or why that cannot be set.
type Lit = (Kind, &'static str, Result<u32, Refusal>);

const LAPTOP: Lit = (Kind::BuiltIn, "", Ok(70));
const MONITOR: &str = "Vista 27Q";
/// A name that does not fit beside a slider.
const WIDE_MONITOR: &str = "Vista UltraWide 34 Curved Studio Edition";

fn screens(state: State) -> Vec<Screen> {
    let lit: Vec<Lit> = match state {
        State::Full => vec![LAPTOP, (Kind::External, MONITOR, Ok(45))],
        State::Failing => vec![
            (Kind::BuiltIn, "", Err(Refusal::Failed)),
            (Kind::External, MONITOR, Err(Refusal::NotSupported)),
        ],
        State::Busy => vec![
            LAPTOP,
            (Kind::External, MONITOR, Ok(100)),
            (Kind::External, WIDE_MONITOR, Ok(0)),
            (Kind::External, "", Err(Refusal::NotSupported)),
        ],
        State::Empty | State::Waiting => Vec::new(),
    };
    let screen = |(kind, name, brightness): Lit| Screen {
        kind,
        name: name.to_owned(),
        brightness: brightness.map(Percent::new),
    };
    lit.into_iter().map(screen).collect()
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let ordinary = APPS.iter().map(|name| name.get(lang).to_owned());
    let tools = (1..).map(|number| format!("{} {number}", TOOL.get(lang)));
    let (reading, names, typed, front): (_, Vec<String>, _, _) = match state {
        State::Full => (ON_BATTERY, ordinary.collect(), TYPED, BROWSER),
        State::Empty => (DESKTOP, Vec::new(), Words::same(""), DESKTOP_SHELL),
        State::Failing => (NEARLY_EMPTY, Vec::new(), TYPED_IN_VAIN, EXPLORER),
        State::Busy => {
            let names = ordinary.chain(tools).take(BUSY_APPS);
            let front = Foreground {
                selected_files: SELECTED,
                ..EXPLORER
            };
            (CHARGING_FULL, names.collect(), TYPED, front)
        }
        State::Waiting => return None,
    };
    let apps = names.into_iter().map(|name| App {
        id: format!("Sample.{name}"),
        name,
    });
    Some(Sample {
        power: Power::from_reading(&reading),
        screens: screens(state),
        catalog: (state != State::Failing).then(|| Catalog::new(apps)),
        typed: typed.get(lang),
        front,
        lang,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::battery::{Alert, Flow};

    #[test]
    fn a_laptop_on_battery_finds_apps_and_offers_actions() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let battery = sample.power.battery.unwrap();
            assert_eq!((battery.percent, battery.flow), (64, Flow::Draining));
            assert_eq!(battery.minutes_left, Some(192));
            assert_eq!(battery.alert(), Alert::None);
            assert_eq!(sample.screens.len(), 2);
            let hits = sample.hits();
            assert!(hits.len() >= 2, "{}", hits.len());
            assert!(hits.iter().all(|hit| !hit.ranges.is_empty()));
            assert!(sample.launcher_note().is_none());
            let quick = sample.quick();
            assert!(quick.iter().any(Quick::is_ready));
        }
    }

    #[test]
    fn a_desktop_pc_has_no_battery_and_nothing_to_offer() {
        let sample = sample(State::Empty, Lang::Nl).unwrap();
        assert!(sample.power.battery.is_none() && sample.screens.is_empty());
        assert!(sample.quick().is_empty());
        assert_eq!(sample.launcher_note(), Some(launcher::HINT.get(Lang::Nl)));
    }

    #[test]
    fn everything_that_can_go_wrong_has_its_sentence() {
        for lang in Lang::ALL {
            let sample = sample(State::Failing, lang).unwrap();
            let battery = sample.power.battery.unwrap();
            assert_eq!(battery.alert(), Alert::Critical);
            assert!(sample.power.saver);
            assert!(
                sample
                    .screens
                    .iter()
                    .all(|screen| screen.brightness.is_err())
            );
            assert_eq!(
                sample.launcher_note(),
                Some(launcher::LIST_FAILED.get(lang))
            );
            let quick = sample.quick();
            assert!(!quick.is_empty() && quick.iter().all(|quick| quick.blocked.is_some()));
        }
    }

    #[test]
    fn a_full_pc_has_sixty_apps_and_four_screens() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            assert_eq!(sample.catalog.as_ref().unwrap().len(), BUSY_APPS);
            assert_eq!(sample.screens.len(), 4);
            assert_eq!(sample.power.battery.unwrap().flow, Flow::Charging);
            assert!(sample.quick().iter().all(Quick::is_ready));
            assert!(sample.texts().iter().any(|text| text.chars().count() > 50));
        }
        assert!(sample(State::Waiting, Lang::Nl).is_none());
    }
}
