//! What comes from elsewhere: the workers of the parts, their timer,
//! Windows, and the rest of the app.

use super::{Late, Stage};
use crate::app::parts::{Changed, Name};
use crate::settings::pages::Page;

impl Stage {
    /// A worker of the part with this number has news.
    pub fn heard(&self, number: usize) {
        let Some(name) = Name::of(number) else {
            return;
        };
        if self.enter(|set, with| set.part(name).heard(with)).is_none() {
            let mut late = self.late.borrow_mut();
            if !late.contains(&Late::Heard(name)) {
                late.push(Late::Heard(name));
            }
        }
    }

    /// The timer of the parts went off.
    pub fn tick(&self) {
        // Windows would repeat it. Whatever is due next sets it again.
        self.arm(None);
        self.enter(|set, with| set.tick(with));
    }

    /// A setting of Windows, its clock or its time zone changed. Most of
    /// what Windows announces makes no difference here.
    pub fn windows_changed(&self, clock_too: bool) {
        let mut look = (self.read_look)();
        let mut is_new = clock_too;
        self.alter(|inner| {
            look.lang = inner.settings.general.language.resolve(look.lang);
            is_new |= inner.look != look;
            inner.host.set_text_scale(look.text_scale);
            inner.look = look;
        });
        if is_new {
            self.tell(Changed::Windows);
        }
    }

    /// Tells every part, and draws what came of it.
    pub fn tell(&self, what: Changed) {
        self.enter(|set, with| {
            set.each(|part| part.changed(what, with));
            with.redraw();
        });
    }

    /// The panel shows something else, or may not show at all.
    pub fn follow(&self) {
        self.enter(|_, _| ());
    }

    /// The page the user chose to have the panel open on.
    pub fn opening_page(&self) -> Page {
        self.inner
            .try_borrow()
            .map_or(Page::Home, |inner| inner.settings.pages.opening())
    }

    /// Shows the window with the settings. Returns whether there is one.
    pub fn show_settings(&self) -> bool {
        self.enter(|set, with| set.settings.show(with))
            .unwrap_or(false)
    }
}
