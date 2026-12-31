//! The AI tools: what they do and ask, and their links. The app behind it
//! is [`AiPart`](crate::app::ai::AiPart), on the hub of
//! [`Start::hub`](super::Start::hub).
//!
//! A question waits on the small notch and on its page. Nothing here
//! answers one: only a press on an answer does.

use super::{Changed, Lend, Lends, Name, Part, Start, With};
use crate::ai::link::Roots;
use crate::app::ai::AiPart;
use crate::pages::Models;
use crate::pages::ai::{AiEffect, AiView};

pub struct Tools {
    pub roots: Roots,
}

pub struct Ai {
    app: AiPart,
    /// The panel is open.
    open: bool,
}

impl Ai {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        // Without a path there is nothing to link the tools to, and the
        // page says so when a switch is turned.
        let exe = std::env::current_exe().unwrap_or_default();
        let app = AiPart::new(
            start.hub.clone(),
            tools.roots,
            start.data.clone(),
            exe,
            start.wake(Name::Ai),
        );
        Self { app, open: false }
    }

    pub fn carry_out(&mut self, effect: AiEffect, with: &mut With<'_>) {
        self.app.carry_out(effect, with.now.ms);
        with.redraw();
    }

    /// How things stand, for the window with the settings.
    pub fn view(&self) -> &AiView {
        self.app.view()
    }

    fn take_in(&mut self, with: &mut With<'_>) {
        let changed = self.app.heard(with.now.ms);
        with.redraw_if(changed);
    }
}

impl Part for Ai {
    fn heard(&mut self, with: &mut With<'_>) {
        self.take_in(with);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        let changed = self.app.follow(with.wants, with.now.ms);
        with.redraw_if(changed);
    }

    /// A question runs out whether anybody looks or not. A notice only
    /// matters on the open panel.
    fn due(&self) -> Option<u64> {
        let waiting = !self.app.view().questions.is_empty();
        self.app.due().filter(|_| waiting || self.open)
    }

    fn tick(&mut self, with: &mut With<'_>) {
        self.take_in(with);
    }

    fn opening(&mut self, with: &mut With<'_>) {
        self.open = true;
        self.take_in(with);
    }

    fn hidden(&mut self, _: &mut With<'_>) {
        self.open = false;
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        if matches!(what, Changed::Answered | Changed::Awake) {
            self.take_in(with);
        }
    }
}

impl Lend for &AiPart {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        self.lend(models);
    }
}

impl Lends for Ai {
    type Lent<'a> = &'a AiPart;

    fn lend(&self) -> &AiPart {
        &self.app
    }
}
