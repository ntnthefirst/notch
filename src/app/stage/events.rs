//! What comes from elsewhere: the workers of the parts, their timer,
//! Windows, and the rest of the app.

use super::{Late, Stage};
use crate::app::parts::{Changed, Name};
use crate::settings_window::Section;
use crate::updates::relay::After;

impl Stage {
    /// A worker of the part with this number has news.
    pub fn heard(&self, number: usize) {
        let Some(name) = Name::of(number) else {
            return;
        };
        if self.enter(|set, with| set.heard(name, with)).is_none() {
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
        let light = self.desk.light_apps();
        let mut is_new = self.chooser.set_windows_colours(light, look.contrast) || clock_too;
        let mut speaks = None;
        self.alter(|inner| {
            let windows_lang = look.lang;
            look.lang = inner.settings.general.language.resolve(windows_lang);
            // The settings follow Windows even while another language is
            // chosen.
            is_new |= std::mem::replace(&mut inner.windows_lang, windows_lang) != windows_lang;
            is_new |= inner.look != look;
            speaks = (inner.look.lang != look.lang).then_some(look.lang);
            inner.host.set_text_scale(look.text_scale);
            inner.look = look;
        });
        if let (Some(lang), Some(speak)) = (speaks, self.speak.borrow().as_ref()) {
            speak(lang);
        }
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

    /// Shows the window with the settings, on `section` when one is asked
    /// for. Returns whether there is one.
    pub fn show_settings(&self, section: Option<Section>) -> bool {
        self.enter(|set, with| set.settings.show(section, with))
            .unwrap_or(false)
    }

    /// This version took over from the one that `after` is about.
    pub fn arrived(&self, after: After) {
        self.enter(|set, with| set.updates.arrived(after, with));
    }

    /// Does what the buttons in the settings do about updates.
    #[cfg(feature = "dev")]
    pub fn update(&self, act: crate::app::updates::UpdateAct) {
        self.enter(|set, with| set.updates.act(act, with));
    }
}
