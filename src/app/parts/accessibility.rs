//! What a screen reader finds on the panel, and what it asks of it. What
//! it needs sits in `src/accessibility` and `src/platform/automation`.
//!
//! Nothing is made until a program asks what is on the panel, or there is
//! something to say. From then on a tree is built of a frame only while
//! someone listens.
//! The text of a field is asked of the page that owns it while such a tree
//! is built, so without a screen reader nothing of it is copied.

use super::{Ask, Part, Set, Start, Wake, With};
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
    /// What was to be said, for a test: without a screen reader nothing
    /// else shows it.
    #[cfg(feature = "dev")]
    pub(crate) said: Vec<String>,
}

impl Accessibility {
    pub fn connect(start: &mut Start<'_>) -> Self {
        Self {
            panel: start.panel,
            wake: start.wake(super::Name::Accessibility),
            host: None,
            #[cfg(feature = "dev")]
            said: Vec::new(),
        }
    }

    /// A screen reader asks what is on the panel, with the two values of
    /// its message. Without an answer Windows says what it knows. After
    /// [`Accessibility::attach`].
    pub fn answer(
        &self,
        wparam: usize,
        lparam: isize,
        parts: &Set,
        with: &mut With<'_>,
    ) -> Option<isize> {
        let host = self.host.as_ref()?;
        host.answer(wparam, lparam, || tree(parts, with))
    }

    /// Tells what changed on the panel, when someone listens.
    pub fn tell(&self, parts: &Set, with: &mut With<'_>) {
        if let Some(host) = &self.host {
            host.drawn(|| tree(parts, with));
        }
    }

    /// Has a screen reader say this.
    pub fn announce(&mut self, words: &str, _: &mut With<'_>) {
        #[cfg(feature = "dev")]
        self.said.push(words.to_owned());
        if let Some(host) = self.attach(self.panel) {
            host.announce(words);
        }
    }

    /// Without it, when Windows refuses, the panel is as it was.
    pub fn attach(&mut self, window: WindowId) -> Option<&Host> {
        if self.host.is_none() {
            let wake = std::sync::Arc::clone(&self.wake);
            self.host = Host::attach(window, move || wake()).ok();
        }
        self.host.as_ref()
    }
}

/// What is on the panel, as the last frame drew it.
fn tree(parts: &Set, with: &mut With<'_>) -> Tree {
    let Some(scene) = with.scene else {
        return Tree::hidden();
    };
    let (shown, panel) = match scene.view {
        Shown::Small(body) => (Target::Small, body),
        Shown::Open(body) => (Target::Open, body),
        Shown::Between(between) => (Target::Open, between.body),
    };
    let has_keyboard = with.wants.has(Want::Keyboard);
    with.lend(parts, |host, cx| {
        let kit = host.kit();
        let text = |id| host.text_of(id, cx).map(str::to_owned);
        let view = View {
            shown,
            lang: cx.lang,
            origin: (scene.origin.x, scene.origin.y),
            panel,
            scale: scene.scale,
            focus: kit.interaction().focused().filter(|_| has_keyboard),
            text: &text,
        };
        Tree::build(kit.frame(), &view)
    })
}

impl Part for Accessibility {
    /// A screen reader asked for something.
    fn heard(&mut self, with: &mut With<'_>) {
        let Some(host) = &self.host else {
            return;
        };
        for request in host.requests() {
            with.ask(Ask::Reader(request));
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
