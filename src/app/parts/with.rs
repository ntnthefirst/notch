//! What a part is given when it is made and every time it is called, and
//! what it can ask for in return.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::Name;
use crate::accessibility::Request;
use crate::ai::hub::Hub;
use crate::app::look::Look;
use crate::app::media::Seat;
use crate::calendar::clock::Clock as WallClock;
use crate::calendar::date::Timestamp;
use crate::calendar::zone::Zones;
use crate::calls::port::Port as Calls;
use crate::hotkeys::GlobalShortcuts;
use crate::look::Chooser;
use crate::motion::Pace;
use crate::pages::effect::Copied;
use crate::pages::{Carried, Context, Effect, HomeModel, Host, Models, Typing, Wall, Wants};
use crate::panel::clock::Clock;
use crate::panel::desk::Desk;
use crate::panel::{Scene, View};
use crate::platform::service_window::{ServiceWindow, message};
use crate::platform::window::WindowId;
use crate::settings::Settings;
use crate::settings::pages::Page;
use crate::smart::restraint::Situation;
use crate::storage::DataDir;
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::clock::SECOND_MS;
use crate::ui::{Env, Id};
use crate::updates::place::Placed;

/// Has [`Part::heard`](super::Part::heard) called, from any thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The time, on both clocks.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Milliseconds on the clock of the app, which never jumps. What the
    /// models count with.
    pub ms: u64,
    /// The same in seconds, for the pages.
    pub seconds: f64,
    pub wall: Wall,
}

impl Moment {
    pub fn read(clock: &dyn Clock, zones: &dyn Zones, zone: &str) -> Self {
        let now = clock.now();
        let unix_ms = clock.wall_ms();
        let seconds = i64::try_from(unix_ms / SECOND_MS).unwrap_or(i64::MAX);
        let local = WallClock::new(zones, zone).local(Timestamp::from_unix_seconds(seconds));
        Self {
            ms: now.millis(),
            seconds: now.seconds(),
            wall: Wall { unix_ms, local },
        }
    }

    /// When the wall clock shows `at`, on the clock of the app. Now, when
    /// that has been.
    pub fn when(&self, at: Timestamp) -> u64 {
        let at = u64::try_from(at.unix_seconds()).unwrap_or(0);
        let wait = at.saturating_mul(SECOND_MS);
        self.ms
            .saturating_add(wait.saturating_sub(self.wall.unix_ms))
    }
}

/// What a part is made with, besides its ports.
pub struct Start<'a> {
    /// The hidden window, for what Windows only tells a window.
    pub service: &'a ServiceWindow,
    /// The window of the panel.
    pub panel: WindowId,
    pub data: DataDir,
    pub settings: &'a Settings,
    pub look: &'a Look,
    /// The language Windows is set to, whatever language is chosen.
    pub windows_lang: Lang,
    /// The pointer and the windows on the desktop, to keep.
    pub desk: &'a Rc<dyn Desk>,
    /// What says why this PC shows no glass.
    pub chooser: &'a Rc<Chooser>,
    pub zones: Arc<dyn Zones + Send + Sync>,
    pub now: Moment,
    pub hub: Rc<RefCell<Hub>>,
    /// The global shortcuts, for the window that shows which of them
    /// another program holds. New ones go with [`Ask::Settings`].
    pub shortcuts: &'a Rc<GlobalShortcuts>,
    /// Who is in a call, and which windows there are. Shared: see
    /// [`With::calls`].
    pub calls: &'a mut dyn Calls,
}

impl Start<'_> {
    /// Has the part `name` called when it is waked.
    pub fn wake(&self, name: Name) -> Wake {
        let handle = self.service.handle();
        let waker = handle.waker_with(message::PARTS, name.number());
        Arc::new(move || waker.wake())
    }
}

/// Something a part wants of the rest of the app. It is done when every
/// part is done with what is going on, so nobody is in the middle of
/// something.
pub enum Ask {
    /// The panel shows something that is no longer so.
    Redraw,
    /// Open the panel, on this page or as it was.
    Open(Option<Page>),
    Close,
    /// Hold the small notch out, or let it go again.
    Notice(bool),
    /// Take the keyboard for the panel, or give it back. The host of the
    /// pages wants this by itself, through `Want::Keyboard`.
    Keyboard(bool),
    /// Do what a page could have asked for.
    Do(Effect),
    /// Put this in the text field that has the keyboard.
    Type(Typing),
    /// Let the user drag this out of the panel. Goes back to the tray, or
    /// to the clipboard, with how it ended.
    Carry(Carried),
    CarryText(Copied),
    /// Change the settings of Notch and keep them. Every part hears of it.
    Settings(Box<dyn FnOnce(&mut Settings)>),
    /// Show the window with the settings.
    ShowSettings,
    /// There is a newer version of Notch, or not any more.
    Newer(bool),
    /// End the app and pass it on to the version that took its place.
    Restart(Placed),
    /// Battery saver is on or off.
    Saving(bool),
    /// Have a screen reader say this.
    Announce(String),
    /// Do what a screen reader asked for.
    Reader(Request),
}

/// What a part has at hand while it is called.
pub struct With<'a> {
    pub now: Moment,
    pub settings: &'a Settings,
    pub look: &'a Look,
    /// The language Windows is set to, whatever language is chosen.
    pub windows_lang: Lang,
    /// The colours of the panel as it is drawn at this moment.
    pub palette: Palette,
    /// Whether battery saver is on.
    pub saving: bool,
    /// What the pages on screen want.
    pub wants: Wants,
    /// The last frame, or `None` while the panel is hidden.
    pub scene: Option<Scene>,
    /// What there is to know for whoever wants to show something that
    /// nobody asked for.
    pub situation: Situation,
    pub host: &'a mut Host,
    /// The port of the calls part, which media and "bring this app to the
    /// front" need as well.
    pub calls: &'a mut dyn Calls,
    /// The pointer, the buttons and the windows on the desktop.
    pub desk: &'a dyn Desk,
    pub panel: WindowId,
    pub asks: &'a mut Vec<Ask>,
}

impl With<'_> {
    pub const fn lang(&self) -> Lang {
        self.look.lang
    }

    pub fn ask(&mut self, ask: Ask) {
        self.asks.push(ask);
    }

    /// The panel shows something that is no longer so.
    pub fn redraw(&mut self) {
        self.ask(Ask::Redraw);
    }

    /// The same, when `changed`: what most parts return from their work.
    pub fn redraw_if(&mut self, changed: bool) {
        if changed {
            self.redraw();
        }
    }

    /// Pixels per DIP of the last frame.
    pub fn scale(&self) -> f32 {
        self.scene.map_or(1.0, |scene| scene.scale)
    }

    /// Where the element `id` stands on the open panel, for what lies on
    /// top of it. Nothing while it moves.
    pub fn seat(&self, id: Id) -> Option<Seat> {
        let scene = self.scene?;
        let View::Open(_) = scene.view else {
            return None;
        };
        Some(Seat {
            frame: self.host.settled(id, self.now.seconds)?,
            panel: scene.origin,
            scale: scene.scale,
        })
    }

    /// Lends the parts to the host of the pages.
    pub fn lend<T>(
        &mut self,
        parts: &super::Set,
        visit: impl FnOnce(&mut Host, &Context<'_>) -> T,
    ) -> T {
        let lent = parts.lend();
        let cx = Context {
            env: Env {
                scale: self.scale(),
                now: self.now.seconds,
                pace: self.scene.map_or(Pace::Full, |scene| scene.pace),
                palette: &self.palette,
                caret_blink: self.look.caret_blink,
            },
            lang: self.look.lang,
            regional: self.look.regional,
            wall: self.now.wall,
            models: Models {
                home: HomeModel::from(self.settings),
                ..lent.models()
            },
        };
        visit(self.host, &cx)
    }
}
