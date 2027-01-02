//! What the parts ask of the rest of the app, done once nobody is held.

use super::content::{gone, take_in};
use super::{Late, Stage};
use crate::app::parts::{Ask, Changed};
use crate::app::tray;
use crate::pages::{Carried, Input};
use crate::platform::window;
use crate::settings::pages::Opens;
use crate::settings::{Settings, store};

/// How much is done in one go. Two parts that keep asking each other
/// for something must not hold up the window; the rest is done with
/// whatever happens next.
const AT_ONCE: usize = 64;

impl Stage {
    /// Does everything that waits, also what that leads to. When somebody
    /// further out is at it, they do this too.
    pub(super) fn work_off(&self) {
        if self.busy.replace(true) {
            return;
        }
        let mut redraw = false;
        for _ in 0..AT_ONCE {
            if let Some(late) = take_first(&self.late) {
                self.catch_up(late);
            } else if let Some(ask) = take_first(&self.asks) {
                if matches!(ask, Ask::Redraw) {
                    redraw = true;
                } else {
                    self.do_ask(ask);
                }
            } else if std::mem::take(&mut redraw) {
                // Once, for everyone who asked.
                self.remote.redraw();
            } else {
                break;
            }
        }
        if redraw {
            // The limit was reached: what was drawn is still out of date.
            self.remote.redraw();
        }
        self.busy.set(false);
    }

    fn catch_up(&self, late: Late) {
        match late {
            Late::Input(input) => {
                self.visit(|set, with| take_in(set, with, input));
            }
            Late::Heard(name) => {
                self.visit(|set, with| set.heard(name, with));
            }
            Late::Hidden => {
                self.alter(|inner| inner.scene = None);
                self.visit(gone);
            }
        }
    }

    fn do_ask(&self, ask: Ask) {
        match ask {
            Ask::Redraw => self.remote.redraw(),
            Ask::Open(Some(page)) => self.remote.open_page(page),
            Ask::Open(None) => self.remote.open(),
            Ask::Close => self.remote.close(),
            Ask::Notice(on) => self.remote.notice(on),
            Ask::Keyboard(on) => self.keyboard(on),
            Ask::Do(effect) => {
                self.visit(|set, with| set.carry_out(effect, with));
            }
            Ask::Type(typing) => {
                self.visit(|set, with| take_in(set, with, Input::Text(typing)));
            }
            Ask::Carry(carried) => self.carry(&carried),
            Ask::CarryText(text) => {
                let end = self.let_others_in(|| self.carry.carry_text(text.as_str()));
                self.visit(|set, with| set.carried_text(&text, end, with));
            }
            Ask::Settings(change) => self.change_settings(change),
            Ask::ShowSettings => {
                let shown = self.visit(|set, with| set.settings.show(None, with));
                if shown == Some(false) {
                    self.remote.open();
                }
            }
            Ask::Newer(there_is) => {
                if let Some(mark) = self.mark.borrow().as_ref() {
                    mark(there_is);
                }
            }
            Ask::Restart(placed) => {
                self.successor.replace(Some(placed));
                // The orderly way out, on which everything is written.
                let _ = window::ask_to_close(self.remote.window());
            }
            Ask::Saving(on) => {
                self.alter(|inner| inner.saving = on);
                self.tell_parts(Changed::Saving);
            }
            Ask::Reader(request) => {
                self.visit(|set, with| {
                    let effects = with.lend(set, |host, cx| host.request(request, cx));
                    with.redraw();
                    for effect in effects {
                        set.carry_out(effect, with);
                    }
                });
            }
            Ask::Announce(words) => {
                self.visit(|set, with| set.accessibility.announce(&words, with));
            }
        }
    }

    fn keyboard(&self, on: bool) {
        if !on {
            self.remote.give_focus_back();
        } else if !self.remote.take_focus_for_typing() {
            // Windows only gives it right after the user did something.
            // The next press or key asks again.
            self.visit(|set, with| take_in(set, with, Input::Blur));
        }
    }

    fn carry(&self, carried: &Carried) {
        let end = self.let_others_in(|| tray::carry(&*self.carry, carried));
        self.visit(|set, with| set.carried(carried, end, with));
    }

    /// Does something during which the panel goes on living: what comes in
    /// meanwhile is worked off there and then.
    fn let_others_in<T>(&self, long: impl FnOnce() -> T) -> T {
        self.busy.set(false);
        let out = long();
        self.busy.set(true);
        out
    }

    fn change_settings(&self, change: Box<dyn FnOnce(&mut Settings)>) {
        let mut now = None;
        self.alter(|inner| {
            change(&mut inner.settings);
            inner.host.set_pages(&inner.settings.pages);
            inner.host.set_pinned(inner.settings.general.mode);
            inner.host.set_bubble(inner.settings.appearance.bubble);
            now = Some(inner.settings.clone());
        });
        let Some(settings) = now else {
            return;
        };
        if let Some(apply) = self.apply.borrow().as_ref() {
            apply(&settings);
        }
        // Read again, so that what this version does not know stays. When
        // it cannot be written the settings hold until the app ends.
        let mut document = store::load(&self.data).value;
        document.set(settings);
        let _ = store::save(&self.data, &document);
        self.tell_parts(Changed::Settings);
        // Another language may have been chosen.
        self.windows_changed(false);
    }

    /// Writes down which page was open last, when it is another one, for
    /// the next time the app runs. A failure costs no more than that.
    pub(super) fn keep_last_page(&self) {
        let mut now = None;
        self.alter(|inner| {
            let last = Opens(inner.host.last());
            if last.0.is_some() && inner.settings.pages.last != last {
                inner.settings.pages.last = last;
                now = Some(inner.settings.clone());
            }
        });
        if let Some(settings) = now {
            let mut document = store::load(&self.data).value;
            document.set(settings);
            let _ = store::save(&self.data, &document);
        }
    }

    fn tell_parts(&self, what: Changed) {
        self.visit(|set, with| {
            set.each(|part| part.changed(what, with));
            with.redraw();
        });
    }
}

fn take_first<T>(queue: &std::cell::RefCell<Vec<T>>) -> Option<T> {
    let mut queue = queue.borrow_mut();
    (!queue.is_empty()).then(|| queue.remove(0))
}
