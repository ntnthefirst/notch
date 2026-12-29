//! The real screen: the windows of the user, as Windows describes them.

use super::{Owner, Rect, Screen, Sources, UserState, Window, WindowId};
use crate::platform::app_bar::AppBar;
use crate::platform::service_window::{Handle, message};
use crate::platform::win_event::ForegroundHook;
use crate::platform::window_facts::{self, Edges, Facts};

/// Windows as the source of what is on screen. The notices arrive at the
/// service window as [`message::FOREGROUND`] and [`message::APP_BAR`].
pub struct SystemScreen {
    window: Handle,
    hook: Option<ForegroundHook>,
    bar: Option<AppBar>,
}

impl SystemScreen {
    /// Nothing is asked of Windows until [`Screen::listen`].
    pub fn new(window: Handle) -> Self {
        Self {
            window,
            hook: None,
            bar: None,
        }
    }

    fn sources(&self) -> Sources {
        Sources {
            foreground: self.hook.is_some(),
            shell: self.bar.is_some(),
        }
    }

    fn register_bar(&mut self) {
        // The old registration ends first: the shell knows a window once.
        self.bar = None;
        self.bar = AppBar::register(self.window.raw(), message::APP_BAR);
    }
}

impl Screen for SystemScreen {
    fn listen(&mut self) -> Sources {
        if self.hook.is_none() {
            self.hook = ForegroundHook::install(self.window.raw(), message::FOREGROUND).ok();
        }
        self.register_bar();
        self.sources()
    }

    fn renew(&mut self) -> Sources {
        self.register_bar();
        self.sources()
    }

    fn foreground(&self) -> Option<Window> {
        window_facts::foreground().map(describe)
    }

    fn window(&self, id: WindowId) -> Option<Window> {
        window_facts::window(id.0).map(describe)
    }

    fn user_state(&self) -> UserState {
        window_facts::user_notification_state().map_or(UserState::Ordinary, UserState::from_code)
    }
}

fn describe(facts: Facts) -> Window {
    let shell = window_facts::shell_process();
    let notch = window_facts::own_process();
    Window {
        id: WindowId(facts.id),
        root: WindowId(facts.root_owner),
        client: rect(facts.client),
        monitor: rect(facts.monitor),
        visible: facts.visible,
        minimized: facts.minimized,
        maximized: facts.maximized,
        framed: facts.framed,
        cloaked: facts.cloaked,
        owner: Owner::of(facts.process, shell, notch),
    }
}

fn rect([left, top, right, bottom]: Edges) -> Rect {
    Rect::new(left, top, right, bottom)
}
