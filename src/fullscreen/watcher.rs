//! Looks at the screen when Windows says something changed, and reports
//! when full-screen starts and ends on the monitor of the panel.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::{Reason, Rect, Screen, Snapshot, Sources, Verdict, WindowId, decide};
use crate::platform::service_window::{
    Message, ServiceWindow, Subscription, message, taskbar_created,
};

/// What the shell sends an app bar when a full-screen app comes or goes.
const FULL_SCREEN_APP: usize = 2;

/// What changed on the monitor of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Something is full-screen now: the panel stays out of the way.
    Started(Reason),
    /// Nothing is full-screen any more.
    Ended,
}

/// Watches for full-screen for as long as this value lives.
pub struct Watcher {
    core: Rc<Core>,
    _subscriptions: Vec<Subscription>,
}

impl Watcher {
    /// Starts watching the monitor with the rectangle `panel_monitor`, in
    /// pixels. `on_change` is called on the thread of the service window.
    /// It is not called for the state at the start: ask
    /// [`Watcher::reason`] for that.
    pub fn attach(
        window: &ServiceWindow,
        mut port: Box<dyn Screen>,
        panel_monitor: Rect,
        on_change: impl FnMut(Change) + 'static,
    ) -> Self {
        let sources = port.listen();
        let core = Rc::new(Core {
            port: RefCell::new(port),
            on_change: RefCell::new(Box::new(on_change)),
            monitor: Cell::new(panel_monitor),
            held: Cell::new(None),
            verdict: Cell::new(Verdict::Clear),
            sources: Cell::new(sources),
        });
        let listen = |message, handle: fn(&Core, Message)| {
            let core = Rc::clone(&core);
            window.subscribe(message, move |values| handle(&core, values))
        };
        let mut subscriptions = vec![
            listen(message::FOREGROUND, |core, _| core.look(Notify::Yes)),
            listen(message::DISPLAY_CHANGE, |core, _| core.look(Notify::Yes)),
            listen(message::APP_BAR, Core::on_app_bar),
        ];
        // Without the number of the broadcast the shell is not asked
        // again after Explorer restarts; the other notices keep coming.
        if let Ok(new_taskbar) = taskbar_created() {
            subscriptions.push(listen(new_taskbar, Core::on_new_taskbar));
        }
        core.look(Notify::No);
        Self {
            core,
            _subscriptions: subscriptions,
        }
    }

    /// Tells the watcher which monitor the panel is on now.
    pub fn set_panel_monitor(&self, monitor: Rect) {
        if self.core.monitor.replace(monitor) != monitor {
            self.core.look(Notify::Yes);
        }
    }

    /// Looks again now, without waiting for Windows to say that
    /// something changed.
    pub fn refresh(&self) {
        self.core.look(Notify::Yes);
    }

    pub fn is_full_screen(&self) -> bool {
        self.core.verdict.get().is_full_screen()
    }

    /// Why the panel has to stay out of the way, if it has to.
    pub fn reason(&self) -> Option<Reason> {
        match self.core.verdict.get() {
            Verdict::FullScreen(reason) => Some(reason),
            Verdict::Clear => None,
        }
    }

    /// Which notices of Windows are coming in.
    pub fn sources(&self) -> Sources {
        self.core.sources.get()
    }
}

/// Whether a look that finds a change calls the owner.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Notify {
    Yes,
    No,
}

struct Core {
    port: RefCell<Box<dyn Screen>>,
    on_change: RefCell<Box<dyn FnMut(Change)>>,
    monitor: Cell<Rect>,
    /// The window that was last found to fill the monitor.
    held: Cell<Option<WindowId>>,
    verdict: Cell<Verdict>,
    sources: Cell<Sources>,
}

impl Core {
    fn look(&self, notify: Notify) {
        let Ok(port) = self.port.try_borrow() else {
            return;
        };
        let snapshot = Snapshot {
            foreground: port.foreground(),
            held: self.held.get().and_then(|id| port.window(id)),
            panel_monitor: self.monitor.get(),
            user: port.user_state(),
        };
        drop(port);
        let decision = decide(&snapshot);
        self.held.set(decision.hold);
        let before = self.verdict.replace(decision.verdict);
        if notify == Notify::No {
            return;
        }
        match (before.is_full_screen(), decision.verdict) {
            (false, Verdict::FullScreen(reason)) => self.emit(Change::Started(reason)),
            (true, Verdict::Clear) => self.emit(Change::Ended),
            _ => {}
        }
    }

    fn on_app_bar(&self, values: Message) {
        // What the shell says is a reason to look, not the answer: it
        // does not say on which monitor.
        if values.wparam == FULL_SCREEN_APP {
            self.look(Notify::Yes);
        }
    }

    fn on_new_taskbar(&self, _: Message) {
        if let Ok(mut port) = self.port.try_borrow_mut() {
            self.sources.set(port.renew());
        }
        self.look(Notify::Yes);
    }

    fn emit(&self, change: Change) {
        // A change found while the owner is still busy with the last one
        // is not passed on; the state can be asked for at any time.
        if let Ok(mut on_change) = self.on_change.try_borrow_mut() {
            on_change(change);
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Shell::ABN_FULLSCREENAPP;

    use super::*;

    #[test]
    fn the_number_of_the_shell_notice_is_that_of_windows() {
        assert_eq!(FULL_SCREEN_APP, ABN_FULLSCREENAPP as usize);
    }
}
