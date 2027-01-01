//! What the panel hands over: its frames, and what the user does on it.

use super::{Late, Stage};
use crate::app::parts::{Set, With};
use crate::geometry::Rect;
use crate::pages::Input;
use crate::panel::{Content, Scene, View};
use crate::platform::window::WindowId;
use crate::render::{Canvas, Result};
use crate::settings::pages::Page;
use crate::ui::Needs;

/// What a frame needs that found the parts held: another try.
const AGAIN: Needs = Needs {
    animating: true,
    wake_at: None,
};

impl Content for Stage {
    fn draw(&self, canvas: &Canvas<'_>, scene: &Scene, fresh: bool) -> Result<Needs> {
        let shows_open = |scene: &Scene| !matches!(scene.view, View::Small(_));
        let mut before = None;
        if !self.alter(|inner| before = inner.scene.replace(*scene)) {
            return Ok(AGAIN);
        }
        let opens = shows_open(scene) && !before.as_ref().is_some_and(shows_open);
        let was_at_rest = before.is_some_and(|before| matches!(before.view, View::Open(_)));
        let closes = was_at_rest && !matches!(scene.view, View::Open(_));
        let drawn = self.hold(|set, with| {
            if fresh {
                with.host.renew();
            }
            if opens {
                self.opens.set(true);
                // Before the first frame: which pages have a use decides
                // which one shows.
                set.widgets.look();
                with.lend(set, |host, cx| host.arrive(cx));
            }
            if closes {
                set.each(|part| part.closing(with));
            }
            with.lend(set, |host, cx| match scene.view {
                View::Small(body) => host.draw_small(canvas, cx, body),
                View::Between(between) => host.draw_between(canvas, cx, between),
                View::Open(body) => host.draw_open(canvas, cx, body),
            })
        });
        // The app has ended when nothing drew: an empty shell is right.
        drawn.unwrap_or(Ok(Needs::default()))
    }

    fn drawn(&self, _: &Scene) {
        self.enter(|set, with| {
            if self.opens.take() {
                set.each(|part| part.opening(with));
            }
            set.drawn(with);
        });
    }

    fn input(&self, input: Input) -> bool {
        // The end of something must not be lost.
        let ends = matches!(
            input,
            Input::Up(_) | Input::Leave | Input::Cancel | Input::Blur
        );
        let kept = ends.then(|| input.clone());
        let held = self.enter(|set, with| take_in(set, with, input));
        if let (None, Some(input)) = (held, kept) {
            self.late.borrow_mut().push(Late::Input(input));
        }
        held.unwrap_or(false)
    }

    fn show(&self, page: Page) {
        self.enter(|set, with| {
            with.lend(set, |host, cx| host.go_to(page, cx));
            with.redraw();
        });
    }

    fn hidden(&self) {
        if !self.alter(|inner| inner.scene = None) {
            self.late.borrow_mut().push(Late::Hidden);
            return;
        }
        self.opens.set(false);
        self.enter(gone);
        self.keep_last_page();
    }

    fn caret(&self) -> Option<Rect> {
        self.inner.try_borrow().ok()?.host.caret_rect()
    }

    fn object(&self, window: WindowId, wparam: usize, lparam: isize) -> Option<isize> {
        self.enter(|set, with| set.reader_object(window, wparam, lparam, with))?
    }
}

/// The panel is gone from the screen.
pub(super) fn gone(set: &mut Set, with: &mut With<'_>) {
    set.each(|part| part.hidden(with));
    with.host.hide();
}

/// Takes in what the user did and has it carried out. Returns whether the
/// press that goes with it belongs to something on the panel.
pub(super) fn take_in(set: &mut Set, with: &mut With<'_>, input: Input) -> bool {
    let only_moved = matches!(input, Input::Move(_));
    let was_held = with.host.is_held();
    let on = |with: &With<'_>| {
        let interaction = with.host.kit().interaction();
        (interaction.hovered(), interaction.pressed())
    };
    let was_on = on(with);
    let effects = with.lend(set, |host, cx| host.input(input, cx));
    let held = with.host.is_held();
    // A pointer that goes over nothing changes nothing.
    let changed = !only_moved || held || was_on != on(with) || !effects.is_empty();
    with.redraw_if(changed);
    for effect in effects {
        set.carry_out(effect, with);
    }
    was_held || held
}
