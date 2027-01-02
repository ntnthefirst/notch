//! The real window: turns its messages into input for the [`Screen`],
//! carries its effects to a [`Delegate`] and paints it.

mod draw;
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
use super::{Model, Screen, Section, SettingsEffect, WindowAct};
use crate::brand::ClassIcons;
use crate::motion::Pace;
use crate::pages::{Input, Typing};
use crate::panel::desk::Desk;
use crate::platform::app_window::{self as calls, AppWindow, Command};
use crate::platform::automation::Host;
use crate::platform::layered::Surface;
use crate::platform::window::{self, WindowId};
use crate::render::Factory;
use crate::storage::DataDir;
use crate::strings::Text;
use crate::theme::Color;

/// The timer of the next frame.
const FRAME: usize = 1;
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
    /// What Windows was asked to say the pointer leaves.
    watched: Option<Area>,
}

/// The two parts of the window the pointer enters and leaves apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Area {
    Inside,
    /// What Windows takes for its title bar.
    Bar,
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
    /// The window is the one in use.
    active: Cell<bool>,
    /// The ground that what Windows draws of the window was dressed for.
    framed: Cell<Option<Color>>,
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
                watched: None,
            }),
            reader: RefCell::new(None),
            icons: RefCell::new(None),
            started: Instant::now(),
            closed: Cell::new(false),
            active: Cell::new(false),
            framed: Cell::new(None),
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
        // What it shows is there as soon as the window is.
        calls::update(id);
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
    pub fn section(&self) -> Option<Section> {
        let state = self.inner.state.try_borrow().ok()?;
        Some(state.screen.section())
    }

    /// The red, green and blue of a pixel of the last frame, for a test.
    #[cfg(feature = "dev")]
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        let state = self.inner.state.try_borrow().ok()?;
        let [blue, green, red, _] = state.surface.as_ref()?.pixel_at(x, y)?;
        Some([red, green, blue])
    }

    /// Goes to this section, as if the user had chosen it.
    pub fn go(&self, section: Section) {
        if let Ok(mut state) = self.inner.state.try_borrow_mut() {
            state.screen.show(section);
        }
        self.refresh();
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

    /// The account that was asked for is there: its form closes.
    pub fn account_added(&self) {
        if let Ok(mut state) = self.inner.state.try_borrow_mut() {
            state.screen.account_added();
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

    fn invalidate(&self, window: WindowId) {
        if let Ok(mut state) = self.state.try_borrow_mut() {
            state.stale = true;
        }
        calls::invalidate(window);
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
            match effect {
                SettingsEffect::Close => {
                    self.close(window);
                    continue;
                }
                SettingsEffect::Window(act) => {
                    self.stand(window, act);
                    continue;
                }
                _ => {}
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

    /// Has Windows change how the window stands. Its button moves away from
    /// under the pointer without the pointer leaving it.
    fn stand(&self, window: WindowId, act: WindowAct) {
        self.input(window, Input::Leave);
        let command = match act {
            WindowAct::Minimize => Command::Minimize,
            WindowAct::Maximize if calls::is_maximized(window) => Command::Restore,
            WindowAct::Maximize => Command::Maximize,
        };
        calls::command(window, command);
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
