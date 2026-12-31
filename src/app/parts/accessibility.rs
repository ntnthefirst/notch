//! What a screen reader finds on the panel, and what it asks of it. What
//! it needs sits in `src/accessibility` and `src/platform/automation`.
//!
//! Nothing is made until a program asks what is on the panel, or there is
//! something to say. From then on a tree is built of a frame only while
//! someone listens.
//!
//! The text of a field is not told: the pages do not lend it.

use super::{Ask, Part, Start, Wake, With};
use crate::accessibility::{Tree, View};
use crate::pages::Want;
use crate::panel::content::View as Shown;
use crate::platform::automation::Host;
use crate::platform::window::WindowId;
use crate::reveal::Target;

pub struct Accessibility {
    panel: WindowId,
    wake: Wake,
    host: Option<Host>,
}

impl Accessibility {
    pub fn connect(start: &mut Start<'_>) -> Self {
        Self {
            panel: start.panel,
            wake: start.wake(super::Name::Accessibility),
            host: None,
        }
    }

    /// A screen reader asks what is on the panel, with the two values of
    /// its message. Without an answer Windows says what it knows.
    pub fn object(
        &mut self,
        window: WindowId,
        wparam: usize,
        lparam: isize,
        with: &mut With<'_>,
    ) -> Option<isize> {
        self.attach(window)?
            .answer(wparam, lparam, || tree(with))
    }

    /// Has a screen reader say this.
    pub fn announce(&mut self, words: &str, _: &mut With<'_>) {
        if let Some(host) = self.attach(self.panel) {
            host.announce(words);
        }
    }

    /// Without it, when Windows refuses, the panel is as it was.
    fn attach(&mut self, window: WindowId) -> Option<&Host> {
        if self.host.is_none() {
            let wake = std::sync::Arc::clone(&self.wake);
            self.host = Host::attach(window, move || wake()).ok();
        }
        self.host.as_ref()
    }
}

/// What is on the panel, as the last frame drew it.
fn tree(with: &With<'_>) -> Tree {
    let Some(scene) = &with.scene else {
        return Tree::hidden();
    };
    let (shown, panel) = match scene.view {
        Shown::Small(body) => (Target::Small, body),
        Shown::Open(body) => (Target::Open, body),
        Shown::Between(between) => (Target::Open, between.body),
    };
    let kit = with.host.kit();
    let has_keyboard = with.wants.has(Want::Keyboard);
    let view = View {
        shown,
        lang: with.look.lang,
        origin: (scene.origin.x, scene.origin.y),
        panel,
        scale: scene.scale,
        focus: kit.interaction().focused().filter(|_| has_keyboard),
        text: &|_| None,
    };
    Tree::build(kit.frame(), &view)
}

impl Part for Accessibility {
    /// A screen reader asked for something, or there is something to say.
    fn heard(&mut self, with: &mut With<'_>) {
        let Some(host) = &self.host else {
            return;
        };
        for request in host.requests() {
            with.ask(Ask::Reader(request));
        }
        host.drawn(|| tree(with));
    }

    fn drawn(&mut self, with: &mut With<'_>) {
        if let Some(host) = &self.host {
            host.drawn(|| tree(with));
        }
    }

    fn hidden(&mut self, _: &mut With<'_>) {
        if let Some(host) = &self.host {
            host.drawn(Tree::hidden);
        }
    }

    fn close(&mut self) {
        self.host = None;
    }
}
