//! A window with a made-up world behind it, for pictures and tests.

use windows::core::Result;

use crate::ai::Tool;
#[cfg(test)]
use crate::dev::offscreen::Offscreen;
#[cfg(test)]
use crate::geometry::Point;
use crate::motion::Pace;
use crate::pages::Input;
use crate::render::Canvas;
use crate::settings::notifications::MutedApp;
#[cfg(test)]
use crate::settings_window::SettingsEffect;
use crate::settings_window::{
    CalendarEntry, LangChoice, Model, Screen, Section, Stance, ToolState,
};
use crate::smart::counters::{AppUsage, Used};
use crate::strings::Lang;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::palette::{DARK, LIGHT, Palette};
#[cfg(test)]
use crate::theme::settings_window::{DEFAULT_SIZE, MIN_SIZE};
use crate::ui::Env;
use crate::ui::Id;
#[cfg(test)]
use crate::ui::Stroke;

/// Which state of the window to show.
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    section: Section,
    first_run: Option<u8>,
    text: f32,
    palette: Colors,
    state: State,
    stance: Stance,
    /// The button of the title bar the pointer is on, and whether it is
    /// held down.
    pointed: Option<(&'static str, bool)>,
}

#[derive(Clone, Copy, Debug)]
enum Colors {
    Dark,
    Light,
    Night,
    Desert,
}

#[derive(Clone, Copy, Debug)]
enum State {
    Usual,
    Bare,
    Long,
    Troubled,
    Editing,
    Removing,
    Clearing,
    Fixed,
}

impl Look {
    pub(super) const fn of(section: Section) -> Self {
        Self {
            section,
            first_run: None,
            text: 1.0,
            palette: Colors::Dark,
            state: State::Usual,
            stance: Stance {
                active: true,
                maximized: false,
            },
            pointed: None,
        }
    }

    pub(super) const fn first_run(step: u8) -> Self {
        let mut look = Self::of(Section::General);
        look.first_run = Some(step);
        look
    }

    pub(super) const fn text(mut self, scale: f32) -> Self {
        self.text = scale;
        self
    }

    pub(super) const fn light(mut self) -> Self {
        self.palette = Colors::Light;
        self
    }

    pub(super) const fn inactive(mut self) -> Self {
        self.stance.active = false;
        self
    }

    pub(super) const fn maximized(mut self) -> Self {
        self.stance.maximized = true;
        self
    }

    /// With the pointer on a button of the title bar.
    pub(super) const fn on(mut self, button: &'static str) -> Self {
        self.pointed = Some((button, false));
        self
    }

    /// With a button of the title bar held down.
    pub(super) const fn holding(mut self, button: &'static str) -> Self {
        self.pointed = Some((button, true));
        self
    }

    pub(super) const fn night(mut self) -> Self {
        self.palette = Colors::Night;
        self
    }

    pub(super) const fn desert(mut self) -> Self {
        self.palette = Colors::Desert;
        self
    }

    const fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    pub(super) const fn bare(self) -> Self {
        self.state(State::Bare)
    }

    pub(super) const fn long(self) -> Self {
        self.state(State::Long)
    }

    pub(super) const fn troubled(self) -> Self {
        self.state(State::Troubled)
    }

    pub(super) const fn editing(self) -> Self {
        self.state(State::Editing)
    }

    pub(super) const fn removing(self) -> Self {
        self.state(State::Removing)
    }

    /// The home page has fixed widgets.
    pub(super) const fn fixed(self) -> Self {
        self.state(State::Fixed)
    }

    pub(super) const fn clearing(self) -> Self {
        self.state(State::Clearing)
    }
}

fn entry(id: u32, name: &str, host: &str, stale: bool) -> CalendarEntry {
    CalendarEntry {
        id,
        name: name.to_owned(),
        host: host.to_owned(),
        colour: (id * 2 % 8) as u8,
        stale,
    }
}

/// A made-up world.
pub(super) fn model(lang: Lang) -> Model {
    let mut model = Model {
        windows_lang: LangChoice(lang),
        data_folder: r"C:\Users\Sam\AppData\Local\Notch".to_owned(),
        calendars: vec![
            entry(1, "Werk", "calendar.example.com", false),
            entry(2, "Lessen", "rooster.example.org", true),
        ],
        tools: Tool::ALL
            .into_iter()
            .map(|tool| ToolState {
                tool,
                installed: tool != Tool::Codex,
                linked: tool == Tool::ClaudeCode,
                busy: false,
                files: sample_files(tool),
            })
            .collect(),
        waved_away: false,
        habits: vec![AppUsage {
            app: "Visual Studio Code".to_owned(),
            pages: vec![Used {
                name: "clipboard".to_owned(),
                uses: 12,
            }],
            formats: Vec::new(),
        }],
        ..Model::default()
    };
    model.settings.notifications.muted.0 = vec![MutedApp {
        key: "mail".to_owned(),
        name: "Mail".to_owned(),
    }];
    model
}

fn lengthen(model: &mut Model) {
    let long = "Lesrooster van de opleiding toegepaste informatica, tweede jaar, groep B";
    model.calendars = vec![entry(
        1,
        long,
        "a-very-long-host-name.calendars.departments.example-university.org",
        true,
    )];
    model.data_folder =
        r"C:\Users\Anne-Sophie van den Broeck\AppData\Local\Notch\profiles\second".to_owned();
}

/// The window, what it is lent and the time it is at.
pub(super) struct Stage {
    pub(super) screen: Screen,
    pub(super) model: Model,
    palette: Palette,
    pointed: Option<(&'static str, bool)>,
    pub(super) now: f64,
}

impl Stage {
    pub(super) fn new(lang: Lang) -> Result<Self> {
        Ok(Self {
            screen: Screen::new()?,
            model: model(lang),
            palette: DARK,
            pointed: None,
            now: 1.0,
        })
    }

    pub(super) fn for_look(look: Look, lang: Lang) -> Result<Self> {
        let mut stage = Self::new(lang)?;
        stage.screen.set_text_scale(look.text);
        stage.palette = match look.palette {
            Colors::Dark => DARK,
            Colors::Light => LIGHT,
            Colors::Night => Palette::high_contrast(&NIGHT_SKY),
            Colors::Desert => Palette::high_contrast(&DESERT),
        };
        stage.screen.stand(look.stance);
        stage.pointed = look.pointed;
        stage.screen.show(look.section);
        if let Some(step) = look.first_run {
            stage.screen.begin_first_run();
            stage.screen.state.first_run = Some(step);
        }
        match look.state {
            State::Usual => {}
            State::Bare => {
                stage.model.calendars.clear();
                stage.model.habits.clear();
            }
            State::Long => lengthen(&mut stage.model),
            State::Fixed => {
                stage.model.settings.home.layout = crate::settings::home::Layout::Fixed;
            }
            State::Troubled => {
                let taken = crate::strings::Text::ShortcutTaken.get(lang);
                stage.model.shortcut_problems[0] = Some(taken.to_owned());
                let failed = crate::strings::Text::AutostartFailed.get(lang);
                stage.screen.notice(Some(failed.to_owned()));
            }
            State::Editing => {
                stage.screen.state.editing = Some((1, 3));
                stage.screen.state.fields.rename = crate::settings_window::fields::filled("Werk");
            }
            State::Removing => {
                use crate::settings_window::state::Pending;
                stage.screen.state.pending = Some(Pending::RemoveCalendar(1));
            }
            State::Clearing => {
                use crate::settings_window::state::Pending;
                stage.screen.state.pending = Some(Pending::ResetHabits);
            }
        }
        Ok(stage)
    }

    pub(super) fn draw_on(&mut self, canvas: &Canvas<'_>, scale: f32) -> Result<()> {
        let env = Env {
            palette: &self.palette,
            pace: Pace::Reduced,
            ..Env::dark(scale, self.now)
        };
        self.screen.draw(canvas, &env, &self.model)?;
        let Some((button, held)) = self.pointed.take() else {
            return Ok(());
        };
        // Where the button is, the first frame has told.
        if let Some(element) = self.screen.kit().frame().get(Id::new(button)) {
            let at = element.rect.center();
            let down = Input::Down {
                at,
                shift: false,
                ctrl: false,
            };
            for input in std::iter::once(Input::Move(at)).chain(held.then_some(down)) {
                let model = &self.model;
                self.screen.input(input, self.now, Pace::Reduced, model);
            }
        }
        self.now += 1.0;
        let env = Env {
            now: self.now,
            ..env
        };
        self.screen.draw(canvas, &env, &self.model).map(drop)
    }
}

#[cfg(test)]
impl Stage {
    /// Draws a frame in a window of `small` or usual size.
    pub(super) fn frame(&mut self, offscreen: &Offscreen, scale: f32, small: bool) -> Result<()> {
        let size = if small { MIN_SIZE } else { DEFAULT_SIZE };
        let target = offscreen.target(size, scale)?;
        target.draw(|canvas| self.draw_on(canvas, scale))
    }

    /// Hands something the user did to the window. Settings that are asked
    /// for are applied to the model, as the app would.
    pub(super) fn act(&mut self, input: Input) -> Vec<SettingsEffect> {
        self.now += 1.0;
        let out = self
            .screen
            .input(input, self.now, Pace::Reduced, &self.model);
        self.apply(&out);
        out
    }

    pub(super) fn apply(&mut self, effects: &[SettingsEffect]) {
        for effect in effects {
            if let SettingsEffect::Change(settings) = effect {
                self.model.settings = (**settings).clone();
            }
        }
    }

    pub(super) fn centre(&self, id: Id) -> Option<Point> {
        let element = self.screen.kit().frame().get(id)?;
        Some(element.rect.center())
    }

    /// Clicks on an element of the last frame.
    pub(super) fn click(&mut self, id: Id) -> Vec<SettingsEffect> {
        let at = self.centre(id).unwrap_or_else(|| panic!("not drawn"));
        let mut out = self.act(Input::Down {
            at,
            shift: false,
            ctrl: false,
        });
        out.extend(self.act(Input::Up(at)));
        out
    }

    pub(super) fn press(&mut self, key: crate::ui::Key) -> Vec<SettingsEffect> {
        self.act(Input::Key(Stroke::new(key)))
    }
}

/// The files linking each tool changes, written as the app writes them.
fn sample_files(tool: Tool) -> Vec<String> {
    let files: &[&str] = match tool {
        Tool::ClaudeCode => &[r"~\.claude.json", r"~\.claude\settings.json"],
        Tool::ClaudeDesktop => &[r"~\AppData\Roaming\Claude\claude_desktop_config.json"],
        Tool::Codex => &[r"~\.codex\config.toml"],
    };
    files.iter().map(|&file| file.to_owned()).collect()
}
