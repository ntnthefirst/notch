//! The real window: turns its messages into input for the [`Screen`],
//! carries its effects to a [`Delegate`] and paints it.

mod events;
mod keys;
mod place;
mod reader;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use windows::core::Result;

use self::keys::Units;
use super::apply::{Handed, Outcome};
use super::{Model, Screen, SettingsEffect};
use crate::brand::{self, ClassIcons};
use crate::motion::Pace;
use crate::pages::{Input, Typing};
use crate::panel::desk::Desk;
use crate::platform::accessibility;
use crate::platform::app_window::{self as calls, AppWindow};
use crate::platform::automation::Host;
use crate::platform::layered::Surface;
use crate::platform::module::Module;
use crate::platform::registry::Key;
use crate::platform::window::{self, WindowId};
use crate::render::Factory;
use crate::storage::DataDir;
use crate::strings::Text;
use crate::theme::palette::{DARK, Palette};
use crate::ui::Env;

/// The timer of the next frame.
const FRAME: usize = 1;
/// Between the frames of an animation, in milliseconds.
const FRAME_MS: u32 = 15;
const BASE_DPI: f32 = 96.0;

/// What the app does for the window.
pub trait Delegate {
    /// What to draw from, asked for every frame and every input.
    fn model(&self) -> Model;
    /// Carries out what was asked, apart from closing and pasting.
    fn carry(&self, effect: SettingsEffect) -> Outcome;
    /// The text on the clipboard, for a paste into a field.
    fn paste(&self) -> Option<String>;
    /// The user closed the window: it can be dropped now.
    fn closed(&self) {}
}

struct State {
    screen: Screen,
    surface: Option<Surface>,
    /// The picture is older than what it has to show.
    stale: bool,
    units: Units,
    /// Windows was asked to say when the pointer leaves.
    watched: bool,
}

/// What the window procedure works on.
struct Inner {
    delegate: Rc<dyn Delegate>,
    desk: Rc<dyn Desk>,
    data: DataDir,
    factory: Factory,
    state: RefCell<State>,
    reader: RefCell<Option<Rc<Host>>>,
    /// Kept for as long as the window shows them.
    icons: RefCell<Option<ClassIcons>>,
    started: Instant,
    closed: Cell<bool>,
}

/// The settings window, at most one of which the app keeps. Dropping it
/// closes it. It stays on the thread that created it.
pub struct SettingsWindow {
    window: AppWindow,
    inner: Rc<Inner>,
    /// It was maximised when it was closed: it opens that way again.
    maximize: Cell<bool>,
}

impl SettingsWindow {
    /// Creates the window, hidden, where it stood last. `class` differs
    /// between profiles. With `first_run` it starts with those screens.
    pub fn create(
        class: &str,
        delegate: Rc<dyn Delegate>,
        desk: Rc<dyn Desk>,
        data: DataDir,
        first_run: bool,
    ) -> Result<Self> {
        let mut screen = Screen::new()?;
        if first_run {
            screen.begin_first_run();
        }
        let inner = Rc::new(Inner {
            delegate,
            desk,
            data,
            factory: Factory::new()?,
            state: RefCell::new(State {
                screen,
                surface: None,
                stale: true,
                units: Units::default(),
                watched: false,
            }),
            reader: RefCell::new(None),
            icons: RefCell::new(None),
            started: Instant::now(),
            closed: Cell::new(false),
        });
        let lang = inner.delegate.model().lang();
        let title = Text::PrefsTitle.get(lang);
        let window = AppWindow::create(class, title, Rc::clone(&inner) as _)?;
        inner.dress(window.id());
        let saved = place::load(&inner.data);
        let rect = saved
            .map(|place| place.rect)
            .or_else(|| inner.desk.monitor().map(place::centred));
        if let Some(rect) = rect {
            calls::place(window.id(), rect);
        }
        let maximize = Cell::new(saved.is_some_and(|place| place.maximized));
        Ok(Self {
            window,
            inner,
            maximize,
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    /// False once the user has closed it: drop it then.
    pub fn is_open(&self) -> bool {
        !self.inner.closed.get() && self.window.is_alive()
    }

    /// Shows the window, or brings it to the front when it shows already.
    pub fn show(&self) {
        let id = self.window.id();
        if self.maximize.take() {
            calls::maximize(id);
        } else {
            window::show_without_activating(id);
        }
        self.inner.desk.give_keyboard_to(id);
        self.refresh();
    }

    /// Where the middle of an element of the last frame is, in pixels of
    /// the inside of the window, for a test that clicks.
    #[cfg(feature = "dev")]
    pub fn centre(&self, element: crate::ui::Id) -> Option<(i32, i32)> {
        let scale = Inner::scale(self.window.id());
        let state = self.inner.state.try_borrow().ok()?;
        let at = state.screen.kit().frame().get(element)?.rect.center();
        Some(((at.x * scale) as i32, (at.y * scale) as i32))
    }

    /// What a screen reader calls the window, for a test.
    #[cfg(feature = "dev")]
    pub fn reader_name(&self) -> &'static str {
        self.inner.tree(self.window.id()).name()
    }

    /// The section on screen, for a test.
    #[cfg(feature = "dev")]
    pub fn section(&self) -> Option<super::Section> {
        let state = self.inner.state.try_borrow().ok()?;
        Some(state.screen.section())
    }

    /// Shows one sentence about something that was done outside the
    /// window, such as linking an AI tool.
    pub fn say(&self, sentence: Option<String>) {
        if let Ok(mut state) = self.inner.state.try_borrow_mut() {
            state.screen.notice(sentence);
        }
        self.refresh();
    }

    /// The calendar that was asked for was added: its fields empty.
    pub fn calendar_added(&self) {
        if let Ok(mut state) = self.inner.state.try_borrow_mut() {
            state.screen.calendar_added();
        }
        self.refresh();
    }

    /// Something the window shows changed outside it.
    pub fn refresh(&self) {
        self.inner.invalidate(self.window.id());
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        // The app quits with the window open: its place is still kept.
        if self.is_open()
            && let Some(place) = calls::placement(self.window.id())
        {
            place::save(&self.inner.data, place);
        }
        let reader = self.inner.reader.borrow_mut().take();
        if let Some(reader) = reader {
            reader.detach();
        }
    }
}

impl Inner {
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn pace(&self) -> Pace {
        Pace::from_reduced(!self.desk.animations())
    }

    fn scale(window: WindowId) -> f32 {
        let dpi = calls::dpi(window);
        if dpi == 0 { 1.0 } else { dpi as f32 / BASE_DPI }
    }

    /// The icons, the title bar and the screen reader.
    fn dress(&self, window: WindowId) {
        let dpi = calls::dpi(window);
        let module = Module::current();
        if let Ok(icons) = module.and_then(|module| brand::class_icons(&module, dpi)) {
            calls::set_icons(window, &icons.large, &icons.small);
            *self.icons.borrow_mut() = Some(icons);
        }
        calls::set_dark_title(window, !apps_use_light_theme());
        let wake = move || {
            let _ = window::post(window, reader::WAKE, 0, 0);
        };
        *self.reader.borrow_mut() = Host::attach(window, wake).ok().map(Rc::new);
    }

    fn invalidate(&self, window: WindowId) {
        if let Ok(mut state) = self.state.try_borrow_mut() {
            state.stale = true;
        }
        calls::invalidate(window);
    }

    /// Draws the frame that is due.
    fn render(&self, window: WindowId) -> Result<()> {
        let model = self.delegate.model();
        let size = calls::inside(window);
        let scale = Self::scale(window);
        calls::set_title(window, Text::PrefsTitle.get(model.lang()));
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        state.stale = false;
        if size.width <= 0 || size.height <= 0 {
            state.surface = None;
            return Ok(());
        }
        let surface = match state.surface.take() {
            Some(surface) if surface.size() == size => surface,
            _ => Surface::new(&self.factory, size, scale)?,
        };
        let contrast = accessibility::contrast_theme().map(|c| Palette::high_contrast(&c));
        let env = Env {
            palette: contrast.as_ref().unwrap_or(&DARK),
            pace: self.pace(),
            caret_blink: accessibility::caret_blink(),
            ..Env::dark(scale, self.now())
        };
        state.screen.set_text_scale(accessibility::text_scale());
        let screen = &mut state.screen;
        let needs = surface.draw(&self.factory, |canvas| screen.draw(canvas, &env, &model))?;
        state.surface = Some(surface);
        let next = if needs.animating {
            Some(FRAME_MS)
        } else {
            needs
                .wake_at
                .map(|at| ((at - self.now()).max(0.0) * 1000.0) as u32 + 1)
        };
        match next {
            // Without a timer the next input draws the next frame.
            Some(ms) => drop(window::start_timer(window, FRAME, ms)),
            None => window::stop_timer(window, FRAME),
        }
        Ok(())
    }

    /// Hands `input` to the screen and carries out what it asks.
    fn input(&self, window: WindowId, input: Input) {
        let model = self.delegate.model();
        let now = self.now();
        let pace = self.pace();
        let effects = match self.state.try_borrow_mut() {
            Ok(mut state) => state.screen.input(input, now, pace, &model),
            Err(_) => return,
        };
        self.perform(window, effects);
        self.invalidate(window);
    }

    fn perform(&self, window: WindowId, effects: Vec<SettingsEffect>) {
        for effect in effects {
            if effect == SettingsEffect::Close {
                self.close(window);
                continue;
            }
            let outcome = self.delegate.carry(effect);
            if let Ok(mut state) = self.state.try_borrow_mut() {
                if outcome.added {
                    state.screen.calendar_added();
                }
                if outcome.sentence.is_some() {
                    state.screen.notice(outcome.sentence);
                }
            }
            match outcome.handed {
                Some(Handed::Close) => self.close(window),
                Some(Handed::Paste) => {
                    if let Some(text) = self.delegate.paste() {
                        self.input(window, Input::Text(Typing::Pasted(text)));
                    }
                }
                _ => {}
            }
        }
    }

    /// Saves where the window stands, lets the screen say what closing
    /// means and destroys it.
    fn close(&self, window: WindowId) {
        if self.closed.replace(true) {
            return;
        }
        if let Some(place) = calls::placement(window) {
            place::save(&self.data, place);
        }
        let model = self.delegate.model();
        let effects = match self.state.try_borrow_mut() {
            Ok(mut state) => {
                state.surface = None;
                state.screen.closing(&model)
            }
            Err(_) => Vec::new(),
        };
        self.perform(window, effects);
        let reader = self.reader.borrow_mut().take();
        if let Some(reader) = reader {
            reader.detach();
        }
        window::stop_timer(window, FRAME);
        window::destroy(window);
        self.delegate.closed();
    }
}

/// Whether apps are to look light, as far as Windows says.
fn apps_use_light_theme() -> bool {
    let themes = Key::open_user(r"Software\Microsoft\Windows\CurrentVersion\Themes");
    themes.is_ok_and(|key| key.dword("Personalize", "AppsUseLightTheme") == Some(1))
}
