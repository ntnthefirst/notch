//! Where the panel, the pages and the parts of the app meet. The panel
//! hands its frames and its input here, the host of the pages draws and
//! says what the user wants, and the parts lend, follow and carry out.
//!
//! One thing happens at a time. Whatever comes in goes through
//! [`Stage::enter`]: the parts and the host are held for as long as it
//! takes, and what they ask of the rest of the app waits in a queue until
//! they are let go of. That matters because much of it, from taking the
//! keyboard to dragging a file, makes Windows call this window again
//! before it returns. See `docs/wiring.md`.

mod asks;
mod content;
mod drops;
mod events;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use super::look::Look;
use super::parts::tools::Tools;
use super::parts::{Ask, Moment, Name, Set, Start, With};
use crate::ai::hub::Hub;
use crate::calendar::zone::Zones;
use crate::calls::port::Port as Calls;
use crate::hotkeys::GlobalShortcuts;
use crate::look::Chooser;
#[cfg(feature = "dev")]
use crate::pages::Context;
use crate::pages::{Host, Input, Want, Wants};
use crate::panel::clock::Clock;
use crate::panel::desk::Desk;
use crate::panel::{Remote, Scene};
use crate::platform::service_window::{Handle, ServiceWindow, timer};
use crate::render::Result;
use crate::reveal::State;
use crate::settings::Settings;
use crate::shelf::carry::Carry;
use crate::smart::restraint::Situation;
use crate::storage::DataDir;
use crate::strings::Lang;
use crate::updates::place::Placed;

/// Reads how Windows is set up.
pub type ReadLook = Box<dyn Fn() -> Look>;
/// Has the settings that are not about a page take effect.
pub type Apply = Box<dyn Fn(&Settings)>;

/// What hears of another language.
pub type Speak = Box<dyn Fn(Lang)>;

/// What hears whether there is a newer version.
pub type Mark = Box<dyn Fn(bool)>;

/// What the stage is built from.
pub struct Build<'a> {
    pub service: &'a ServiceWindow,
    pub remote: Remote,
    pub desk: Rc<dyn Desk>,
    pub clock: Rc<dyn Clock>,
    pub zones: Arc<dyn Zones + Send + Sync>,
    pub look: ReadLook,
    pub chooser: Rc<Chooser>,
    pub data: DataDir,
    pub settings: Settings,
    pub hub: Rc<RefCell<Hub>>,
    pub shortcuts: &'a Rc<GlobalShortcuts>,
    pub calls: Box<dyn Calls>,
    pub carry: Box<dyn Carry>,
    pub tools: Tools,
}

pub struct Stage {
    inner: RefCell<Inner>,
    remote: Remote,
    window: Handle,
    desk: Rc<dyn Desk>,
    clock: Rc<dyn Clock>,
    zones: Arc<dyn Zones + Send + Sync>,
    read_look: ReadLook,
    /// Knows whether the panel is glass or solid, light or dark, and so its
    /// colours.
    chooser: Rc<Chooser>,
    apply: RefCell<Option<Apply>>,
    speak: RefCell<Option<Speak>>,
    mark: RefCell<Option<Mark>>,
    /// The new version that takes over once the app has ended.
    successor: RefCell<Option<Placed>>,
    data: DataDir,
    carry: Box<dyn Carry>,
    /// What the parts asked for and is still to be done.
    asks: RefCell<Vec<Ask>>,
    /// What came in while the parts were held, and must not be lost.
    late: RefCell<Vec<Late>>,
    /// Somebody further out is working off the two queues.
    busy: Cell<bool>,
    /// What the one timer of the parts is set to.
    timer: Cell<Option<u64>>,
    /// The panel started to open in the frame that is being drawn.
    opens: Cell<bool>,
    closed: Cell<bool>,
}

/// What is held while something happens.
struct Inner {
    host: Host,
    set: Set,
    calls: Box<dyn Calls>,
    settings: Settings,
    look: Look,
    /// The language Windows is set to, whatever language is chosen.
    windows_lang: Lang,
    saving: bool,
    wants: Wants,
    scene: Option<Scene>,
}

/// Something that came in at a bad moment.
#[derive(PartialEq)]
enum Late {
    Input(Input),
    Heard(Name),
    Hidden,
}

impl Stage {
    pub fn new(build: Build<'_>) -> Result<Self> {
        let mut look = (build.look)();
        build
            .chooser
            .set_windows_colours(build.desk.light_apps(), look.contrast);
        let windows_lang = look.lang;
        look.lang = build.settings.general.language.resolve(windows_lang);
        let mut host = Host::new()?;
        host.set_pages(&build.settings.pages);
        host.set_pinned(build.settings.general.mode);
        host.set_bubble(build.settings.appearance.bubble);
        host.set_text_scale(look.text_scale);
        let mut calls = build.calls;
        let mut start = Start {
            service: build.service,
            panel: build.remote.window(),
            data: build.data.clone(),
            settings: &build.settings,
            look: &look,
            windows_lang,
            desk: &build.desk,
            chooser: &build.chooser,
            zones: Arc::clone(&build.zones),
            now: Moment::read(&*build.clock, &*build.zones, &look.zone),
            hub: build.hub,
            shortcuts: build.shortcuts,
            calls: &mut *calls,
        };
        let set = Set::connect(build.tools, &mut start);
        Ok(Self {
            inner: RefCell::new(Inner {
                host,
                set,
                calls,
                settings: build.settings,
                look,
                windows_lang,
                saving: false,
                wants: Wants::NONE,
                scene: None,
            }),
            remote: build.remote,
            window: build.service.handle(),
            desk: build.desk,
            clock: build.clock,
            zones: build.zones,
            read_look: build.look,
            chooser: build.chooser,
            apply: RefCell::new(None),
            speak: RefCell::new(None),
            mark: RefCell::new(None),
            successor: RefCell::new(None),
            data: build.data,
            carry: build.carry,
            asks: RefCell::default(),
            late: RefCell::default(),
            busy: Cell::new(false),
            timer: Cell::new(None),
            opens: Cell::new(false),
            closed: Cell::new(false),
        })
    }

    /// Who has the settings take effect that are not about a page, such as
    /// the shortcuts, when a part changes them.
    pub fn on_settings(&self, apply: Apply) {
        self.apply.replace(Some(apply));
    }

    /// The language the app speaks now.
    pub fn lang(&self) -> Lang {
        let held = self.inner.try_borrow();
        held.map_or(Lang::En, |inner| inner.look.lang)
    }

    /// Who hears of another language that is not a part, such as the icon
    /// in the notification area.
    pub fn on_language(&self, speak: Speak) {
        self.speak.replace(Some(speak));
    }

    /// Who hears that there is a newer version and is not a part.
    pub fn on_newer(&self, mark: Mark) {
        self.mark.replace(Some(mark));
    }

    /// The version that the app is to be passed on to, when it ends for
    /// that.
    pub fn take_successor(&self) -> Option<Placed> {
        self.successor.take()
    }

    /// Lets something happen, has every part follow it, and then does what
    /// they asked for. Nothing when the parts are held already, further
    /// out, or when the app has ended.
    fn enter<T>(&self, act: impl FnOnce(&mut Set, &mut With<'_>) -> T) -> Option<T> {
        let out = self.visit(act)?;
        self.work_off();
        Some(out)
    }

    /// The same, without doing what they asked for.
    fn visit<T>(&self, act: impl FnOnce(&mut Set, &mut With<'_>) -> T) -> Option<T> {
        let (out, due) = self.hold(|set, with| {
            let had_keyboard = with.wants.has(Want::Keyboard);
            let out = act(set, with);
            with.wants = with.lend(set, |host, cx| host.wants(cx));
            // What happened may have begun or ended a focus session.
            with.situation.focus_running = set.focus.is_running(with.now.ms);
            set.follow(with);
            let wants_keyboard = with.wants.has(Want::Keyboard);
            if wants_keyboard != had_keyboard {
                with.ask(Ask::Keyboard(wants_keyboard));
            }
            (out, set.due())
        })?;
        self.arm(due);
        Some(out)
    }

    /// Holds the parts and the host for `act`.
    fn hold<T>(&self, act: impl FnOnce(&mut Set, &mut With<'_>) -> T) -> Option<T> {
        if self.closed.get() {
            return None;
        }
        let mut inner = self.inner.try_borrow_mut().ok()?;
        let Inner {
            host,
            set,
            calls,
            settings,
            look,
            windows_lang,
            saving,
            wants,
            scene,
        } = &mut *inner;
        let now = Moment::read(&*self.clock, &*self.zones, &look.zone);
        let mut asks = Vec::new();
        let mut with = With {
            now,
            settings,
            look,
            windows_lang: *windows_lang,
            // Asked here and not kept: in a frame this is after the
            // presenter chose, which may have found that glass fails.
            palette: self.chooser.palette(),
            saving: *saving,
            wants: *wants,
            scene: *scene,
            situation: Situation {
                focus_running: set.focus.is_running(now.ms),
                full_screen: self.remote.state() == State::Suppressed,
                screen_sharing: set.calls.shares_screen(),
            },
            host,
            calls: &mut **calls,
            desk: &*self.desk,
            panel: self.remote.window(),
            asks: &mut asks,
        };
        let out = act(set, &mut with);
        *wants = with.wants;
        drop(inner);
        self.asks.borrow_mut().append(&mut asks);
        Some(out)
    }

    /// Changes something the parts read, before they hear of it.
    fn alter(&self, change: impl FnOnce(&mut Inner)) -> bool {
        self.inner
            .try_borrow_mut()
            .map(|mut inner| change(&mut inner))
            .is_ok()
    }

    /// Sets the one timer to the earliest moment a part has something to
    /// do, and stops it when there is none.
    fn arm(&self, due: Option<u64>) {
        if self.timer.replace(due) == due {
            return;
        }
        let Some(due) = due else {
            self.window.stop_timer(timer::PARTS);
            return;
        };
        let wait = due.saturating_sub(self.clock.now().millis());
        // Windows has a longest wait. Fired early, it is set again.
        let wait = u32::try_from(wait).unwrap_or(u32::MAX).min(i32::MAX as u32);
        // Windows only refuses a timer to a window that is going away, and
        // then the app is going with it.
        let _ = self.window.start_timer(timer::PARTS, wait.max(1));
    }

    /// The app ends, or Windows does: every part writes what it has to and
    /// stops. Nothing happens here any more after that.
    pub fn close(&self) {
        if self.closed.get() {
            return;
        }
        let closed = self.alter(|inner| inner.set.each(|part| part.close()));
        self.closed.set(closed);
        self.arm(None);
    }

    /// What the one timer is set to, on the clock of the app.
    #[cfg(feature = "dev")]
    pub fn timer(&self) -> Option<u64> {
        self.timer.get()
    }

    /// What the pages on screen want.
    #[cfg(feature = "dev")]
    pub fn wants(&self) -> Wants {
        self.inner.borrow().wants
    }

    /// Looks at the host and at what it is lent, for a test that wants to
    /// know what is on screen. Nothing once the app has ended.
    #[cfg(feature = "dev")]
    pub fn look_at<T>(&self, look: impl FnOnce(&Host, &Context<'_>) -> T) -> Option<T> {
        self.hold(|set, with| with.lend(set, |host, cx| look(host, cx)))
    }

    /// What a screen reader was to be told since the last look.
    #[cfg(feature = "dev")]
    pub fn take_announced(&self) -> Vec<String> {
        let taken = self.hold(|set, _| std::mem::take(&mut set.accessibility.said));
        taken.unwrap_or_default()
    }

    /// Has something done as if a part had asked for it.
    #[cfg(feature = "dev")]
    pub fn ask(&self, ask: Ask) {
        self.enter(|_, with| with.ask(ask));
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.close();
    }
}
