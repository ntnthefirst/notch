//! Ties the clipboard history to the service window, where Windows
//! reports every change of the clipboard.

use std::cell::{Ref, RefCell};
use std::rc::Rc;
use std::time::SystemTime;

use super::history::Limits;
use super::item::ItemId;
use super::paste::PasteMode;
use super::port::{Form, PasteError, PasteTarget, Port, ReadError, Subscription as Listening};
use super::watch::{Outcome, Watch};
use crate::platform::service_window::{
    Handle, Message, ServiceWindow, Subscription, message, timer,
};
use crate::theme::clipboard::{BUSY_RETRIES, BUSY_RETRY_MS};

/// The clipboard history of the app, kept up to date for as long as this
/// value lives. Dropping it ends the listening and frees everything that
/// was kept.
pub struct LiveHistory {
    core: Rc<Core>,
    _routes: [Subscription; 2],
}

struct Core {
    window: Handle,
    state: RefCell<State>,
    /// Told what became of each change.
    on_outcome: RefCell<Box<dyn FnMut(Outcome)>>,
}

struct State {
    /// Keeps Windows reporting changes. `None` until
    /// [`LiveHistory::listen`].
    listening: Option<Box<dyn Listening>>,
    port: Box<dyn Port>,
    watch: Watch,
    /// The looks still to take at a change during which another program
    /// held the clipboard, while the timer for the next one runs.
    retries: Option<u32>,
}

impl LiveHistory {
    /// Starts routing on the service window. `on_outcome` is called, on
    /// the thread of that window, with what became of each change.
    /// Nothing is asked of the clipboard until [`LiveHistory::listen`].
    pub fn attach(
        window: &ServiceWindow,
        port: Box<dyn Port>,
        limits: Limits,
        on_outcome: impl FnMut(Outcome) + 'static,
    ) -> Self {
        let core = Rc::new(Core {
            window: window.handle(),
            state: RefCell::new(State {
                listening: None,
                port,
                watch: Watch::new(limits),
                retries: None,
            }),
            on_outcome: RefCell::new(Box::new(on_outcome)),
        });
        let route = |message: u32, handle: fn(&Core, Message)| {
            let core = Rc::clone(&core);
            window.subscribe(message, move |values| handle(&core, values))
        };
        let routes = [
            route(message::CLIPBOARD_CHANGE, Core::on_change),
            route(message::TIMER, Core::on_timer),
        ];
        Self {
            core,
            _routes: routes,
        }
    }

    /// Asks Windows to report every change from now on. What is on the
    /// clipboard already is left alone: nobody saw it being copied.
    pub fn listen(&self) -> Result<(), ReadError> {
        let mut state = self
            .core
            .state
            .try_borrow_mut()
            .map_err(|_| ReadError::Busy)?;
        if state.listening.is_none() {
            state.listening = Some(state.port.subscribe()?);
        }
        Ok(())
    }

    /// Stops the reports of Windows until [`LiveHistory::listen`] is
    /// called again. What is copied meanwhile is never looked at.
    pub fn stop_listening(&self) -> Result<(), ReadError> {
        let mut state = self
            .core
            .state
            .try_borrow_mut()
            .map_err(|_| ReadError::Busy)?;
        state.listening = None;
        state.retries = None;
        self.core.window.stop_timer(timer::CLIPBOARD_RETRY);
        Ok(())
    }

    /// The history and its pictures, lent for as long as a frame draws
    /// them. A change that is reported meanwhile is missed, so let go
    /// before the thread handles its messages again. `None` while a
    /// change is being looked at.
    pub fn borrow(&self) -> Option<Ref<'_, Watch>> {
        let state = self.core.state.try_borrow().ok()?;
        Some(Ref::map(state, |state| &state.watch))
    }

    /// Puts a text on the clipboard that is not an item of the history,
    /// such as the answer to a sum.
    pub fn write_text(&self, text: &str) -> Result<(), PasteError> {
        let mut state = self
            .core
            .state
            .try_borrow_mut()
            .map_err(|_| PasteError::Busy)?;
        state.port.write(&[Form::Text(text)])
    }

    /// The text on the clipboard at this moment, when it may be read.
    pub fn read_text(&self) -> Result<Option<String>, ReadError> {
        let mut state = self
            .core
            .state
            .try_borrow_mut()
            .map_err(|_| ReadError::Busy)?;
        let state = &mut *state;
        state.watch.read_text(state.port.as_mut())
    }

    /// Reads the history and its pictures, for showing them. `None` while
    /// a change is being looked at.
    pub fn view<R>(&self, read: impl FnOnce(&Watch) -> R) -> Option<R> {
        let state = self.core.state.try_borrow().ok()?;
        Some(read(&state.watch))
    }

    /// Changes the history: pins, deletes or clears. `None` while a change
    /// is being looked at, and then nothing was changed.
    pub fn edit<R>(&self, change: impl FnOnce(&mut Watch) -> R) -> Option<R> {
        let mut state = self.core.state.try_borrow_mut().ok()?;
        Some(change(&mut state.watch))
    }

    /// The window the user works in. Ask before the panel takes the
    /// keyboard, and paste into the answer.
    pub fn focused(&self) -> Option<PasteTarget> {
        self.core.state.try_borrow().ok()?.port.focused()
    }

    /// Puts an item back on the clipboard, in the forms `mode` asks for.
    pub fn copy(&self, id: ItemId, mode: PasteMode) -> Result<(), PasteError> {
        let mut state = self
            .core
            .state
            .try_borrow_mut()
            .map_err(|_| PasteError::Busy)?;
        let state = &mut *state;
        state.watch.copy(state.port.as_mut(), id, mode)
    }

    /// Puts an item back on the clipboard and has it pasted into `target`.
    /// Only for a click or key press of the user on that item, once the
    /// key is up again.
    pub fn paste(
        &self,
        id: ItemId,
        mode: PasteMode,
        target: PasteTarget,
    ) -> Result<(), PasteError> {
        let mut state = self
            .core
            .state
            .try_borrow_mut()
            .map_err(|_| PasteError::Busy)?;
        let state = &mut *state;
        state.watch.paste(state.port.as_mut(), id, mode, target)
    }
}

impl Drop for LiveHistory {
    fn drop(&mut self) {
        // A look that was still to be taken is given up.
        self.core.window.stop_timer(timer::CLIPBOARD_RETRY);
    }
}

impl Core {
    fn on_change(&self, _: Message) {
        // A change that still waited for another look is overtaken by
        // this one.
        self.look(BUSY_RETRIES);
    }

    fn on_timer(&self, values: Message) {
        if values.wparam != timer::CLIPBOARD_RETRY {
            return;
        }
        // While the state is in use the timer runs on and comes again.
        let Ok(mut state) = self.state.try_borrow_mut() else {
            return;
        };
        self.window.stop_timer(timer::CLIPBOARD_RETRY);
        let waiting = state.retries.take();
        drop(state);
        if let Some(left) = waiting {
            self.look(left);
        }
    }

    /// Looks at the clipboard once. When another program holds it open,
    /// the look is taken again a little later, `retries` times at most,
    /// and only the last one is reported.
    fn look(&self, retries: u32) {
        let outcome = {
            let Ok(mut state) = self.state.try_borrow_mut() else {
                return;
            };
            let state = &mut *state;
            // Without a subscription nothing of Windows is behind the
            // message, and the clipboard is none of the app's business.
            if state.listening.is_none() {
                return;
            }
            let outcome = state
                .watch
                .on_change(state.port.as_mut(), SystemTime::now());
            let was_waiting = state.retries.take().is_some();
            let again = outcome == Outcome::Failed(ReadError::Busy) && retries > 0;
            if again && self.start_retry() {
                state.retries = Some(retries - 1);
                return;
            }
            if was_waiting {
                self.window.stop_timer(timer::CLIPBOARD_RETRY);
            }
            outcome
        };
        // Told with the state free again, so that the listener can read
        // the history at once.
        if let Ok(mut tell) = self.on_outcome.try_borrow_mut() {
            tell(outcome);
        }
    }

    /// Starts the timer for another look. Without a timer there is no
    /// later look, and the change counts as missed.
    fn start_retry(&self) -> bool {
        self.window
            .start_timer(timer::CLIPBOARD_RETRY, BUSY_RETRY_MS)
            .is_ok()
    }
}
