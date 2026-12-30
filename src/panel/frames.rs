//! Puts the frames of the panel on screen, with what stands on it.

use std::rc::Rc;

use super::content::{Content, Scene};
use super::handler::Core;
use super::presenter::Frame;
use crate::motion::Pace;
use crate::platform::px::PxRect;
use crate::platform::window::{self, WindowId};
use crate::ui::Needs;

impl Core {
    pub(super) fn content(&self) -> Option<Rc<dyn Content>> {
        self.content.try_borrow().ok()?.clone()
    }

    pub(super) fn present(&self, window: WindowId, frame: &Frame) {
        let now = self.clock.now();
        let pace = self
            .controller
            .try_borrow()
            .map_or(Pace::Full, |controller| controller.pace());
        let scene = Scene::of(frame, now, pace);
        let content = self.content();
        let shown = scene.zip(content.as_deref());
        if shown.is_none() {
            // Only the strip that waits for a drag is left.
            self.content_gone();
        }
        #[cfg(feature = "dev")]
        let started = std::time::Instant::now();
        let Ok(mut presenter) = self.presenter.try_borrow_mut() else {
            return;
        };
        let mut needs = Needs::default();
        let presented = presenter.present(window, frame, &mut |canvas, fresh| {
            // The canvas may be new since a frame without anything on it.
            let is_new = self.canvas_new.get() || fresh;
            self.canvas_new.set(is_new);
            if let Some((scene, content)) = &shown {
                needs = content.draw(canvas, scene, is_new)?;
                self.canvas_new.set(false);
            }
            Ok(())
        });
        if presented.is_err() {
            // Whatever broke, the next frame starts from nothing.
            presenter.release();
            drop(presenter);
            self.drive(window, |controller, now, _| controller.undrawn(now));
            return;
        }
        drop(presenter);
        #[cfg(feature = "dev")]
        self.count_frame(started.elapsed());
        if !self.on_screen.replace(true) {
            window::show_without_activating(window);
            let _ = window::place_on_top(window, PxRect::at(frame.origin, frame.size));
        }
        self.drive(window, |controller, now, _| controller.drawn(now, needs));
        if let Some((scene, content)) = shown {
            self.content_on.set(true);
            content.drawn(&scene);
        }
    }

    /// Takes the panel off the screen. What stands on it hears so first,
    /// while the window is still there.
    pub(super) fn leave_screen(&self, window: WindowId) {
        self.content_gone();
        window::hide(window);
        self.on_screen.set(false);
        if let Ok(mut presenter) = self.presenter.try_borrow_mut() {
            presenter.release();
        }
    }

    /// Tells what stands on the panel that it is gone from the screen,
    /// when it was there.
    pub(super) fn content_gone(&self) {
        if self.content_on.replace(false) {
            if let Some(content) = self.content() {
                content.hidden();
            }
        }
    }

    #[cfg(feature = "dev")]
    fn count_frame(&self, took: std::time::Duration) {
        let mut stats = self.stats.get();
        stats.frames += 1;
        stats.total += took;
        stats.longest = stats.longest.max(took);
        self.stats.set(stats);
    }
}
