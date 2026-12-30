//! What screen readers are told and what they ask.

use std::rc::Rc;

use super::Inner;
use crate::accessibility::{Tree, View};
use crate::geometry::Rect;
use crate::platform::app_window as calls;
use crate::platform::automation::Host;
use crate::platform::window::WindowId;
use crate::reveal::Target;
use crate::strings::Text;

/// The message the screen reader's side posts when it has requests.
pub(super) const WAKE: u32 = 0;

impl Inner {
    fn host(&self) -> Option<Rc<Host>> {
        self.reader.borrow().clone()
    }

    pub(super) fn tree(&self, window: WindowId) -> Tree {
        let model = self.delegate.model();
        let scale = Self::scale(window);
        let size = calls::inside(window);
        let origin = calls::inside_origin(window);
        let state = self.state.borrow();
        let kit = state.screen.kit();
        let text = |id| state.screen.text_of(id);
        let view = View {
            shown: Target::Open,
            lang: model.lang(),
            origin: (origin.x, origin.y),
            panel: Rect::new(
                0.0,
                0.0,
                size.width as f32 / scale,
                size.height as f32 / scale,
            ),
            scale,
            focus: kit.interaction().focused(),
            text: &text,
        };
        Tree::build(kit.frame(), &view).named(Text::PrefsTitle.get(view.lang))
    }

    /// Tells what changed, when someone listens.
    pub(super) fn tell(&self, window: WindowId) {
        if let Some(host) = self.host() {
            host.drawn(|| self.tree(window));
        }
    }

    pub(super) fn object(&self, window: WindowId, wparam: usize, lparam: isize) -> Option<isize> {
        self.host()?.answer(wparam, lparam, || self.tree(window))
    }

    /// Carries out what a screen reader asked for.
    pub(super) fn asked(&self, window: WindowId) {
        let Some(host) = self.host() else {
            return;
        };
        for request in host.requests() {
            let model = self.delegate.model();
            let (pace, now) = (self.pace(), self.now());
            let effects = match self.state.try_borrow_mut() {
                Ok(mut state) => state.screen.request(request, &model, pace, now),
                Err(_) => continue,
            };
            self.perform(window, effects);
        }
        self.invalidate(window);
    }
}
