//! How the window looks: its colours, what Windows draws around it, and
//! the frames of its inside.

use windows::core::Result;

use super::{FRAME, Inner, reader};
use crate::brand;
use crate::platform::accessibility;
use crate::platform::app_window as calls;
use crate::platform::automation::Host;
use crate::platform::layered::Surface;
use crate::platform::module::Module;
use crate::platform::window::{self, WindowId};
use crate::settings::appearance::Colours;
use crate::settings_window::Stance;
use crate::strings::Text;
use crate::theme::palette::{DARK, LIGHT, Palette};
use crate::ui::Env;
use std::rc::Rc;

/// Between the frames of an animation, in milliseconds.
const FRAME_MS: u32 = 15;

impl Inner {
    /// The colours of this moment: those of a contrast theme, and otherwise
    /// light or dark as the user wants it.
    pub(super) fn palette(&self, colours: Colours) -> Palette {
        match accessibility::contrast_theme() {
            Some(contrast) => Palette::high_contrast(&contrast),
            None if colours.are_light(self.desk.light_apps()) => LIGHT,
            None => DARK,
        }
    }

    /// Which colours the user wants.
    pub(super) fn colours(&self) -> Colours {
        self.delegate.model().settings.appearance.colours
    }

    /// Dresses what Windows draws of the window in the same colours.
    pub(super) fn frame(&self, window: WindowId, palette: &Palette) {
        self.framed.set(Some(palette.shell));
        calls::dress_frame(window, !palette.is_light(), palette.shell);
        calls::extend_top(window);
    }

    /// The icons, the frame and the screen reader.
    pub(super) fn dress(&self, window: WindowId) {
        let dpi = calls::dpi(window);
        let module = Module::current();
        if let Ok(icons) = module.and_then(|module| brand::class_icons(&module, dpi)) {
            calls::set_icons(window, &icons.large, &icons.small);
            *self.icons.borrow_mut() = Some(icons);
        }
        calls::remeasure(window);
        self.frame(window, &self.palette(self.colours()));
        let wake = move || {
            let _ = window::post(window, reader::WAKE, 0, 0);
        };
        *self.reader.borrow_mut() = Host::attach(window, wake).ok().map(Rc::new);
    }

    /// Draws the frame that is due.
    pub(super) fn render(&self, window: WindowId) -> Result<()> {
        let model = self.delegate.model();
        let size = calls::inside(window);
        let scale = Self::scale(window);
        calls::set_title(window, Text::PrefsTitle.get(model.lang()));
        let palette = self.palette(model.settings.appearance.colours);
        if self.framed.get() != Some(palette.shell) {
            self.frame(window, &palette);
        }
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
        let env = Env {
            palette: &palette,
            pace: self.pace(),
            caret_blink: accessibility::caret_blink(),
            ..Env::dark(scale, self.now())
        };
        state.screen.set_text_scale(accessibility::text_scale());
        let screen = &mut state.screen;
        screen.stand(Stance {
            active: self.active.get(),
            maximized: calls::is_maximized(window),
        });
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
}
