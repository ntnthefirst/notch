//! The notifications page: the apps that sent something on the left, and
//! on the right what the chosen one said. Below that, what can be done
//! with it, and the switch that hides what notifications say.
//!
//! What a notification says is drawn and handed to a screen reader, and
//! goes nowhere else.

mod apps;
mod lines;
mod state;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

pub use state::{NotificationsEffect, NotificationsState, NotificationsTrouble};

use super::context::Context;
use super::effect::{Effect, Reply};
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Page, PageId};
use super::shared::Place;
use super::text;
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::notifications::{Group, ListenError};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, SPACE, STATE_WIDTH};
use crate::theme::notifications::{APPS_WIDTH, ASK_BALANCE};
use crate::theme::pages::ZONE_GAP;
use crate::theme::typography::BODY;
use crate::ui::{Action, Button, Id, Scroll, Status, Symbol, Tone, Ui};

/// Every element of the page is named under this.
const NOTIFICATIONS: Id = Id::new("notifications");
const APPS_AREA: Id = NOTIFICATIONS.child("apps-area");
const LINES_AREA: Id = NOTIFICATIONS.child("lines-area");
const STATE: Id = NOTIFICATIONS.child("state");
const ALLOW: Id = NOTIFICATIONS.child("allow");
const PRIVACY: Id = NOTIFICATIONS.child("privacy");

/// What the right zone is about: an app with notifications, or one that is
/// muted, by the key of the app.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    App(String),
    Muted(String),
}

/// The notifications page. It keeps which app is chosen and how far the two
/// lists are scrolled; nothing that was said.
#[derive(Debug, Default)]
pub struct Notifications {
    chosen: Option<Choice>,
    /// What the right zone showed in the last frame: its buttons are about
    /// that, whatever arrived since.
    drawn: Option<Choice>,
    apps: Scroll,
    lines: Scroll,
    /// The row that was brought into view for the keyboard.
    revealed: Option<Id>,
}

/// The chosen app as long as it is there, else the first there is.
fn choice(
    chosen: Option<&Choice>,
    groups: &[Group<'_>],
    state: &NotificationsState<'_>,
) -> Option<Choice> {
    let there = |choice: &&Choice| match choice {
        Choice::App(key) => groups.iter().any(|group| group.key == key),
        Choice::Muted(key) => state.muted.iter().any(|app| app.key == *key),
    };
    let first = || {
        let app = groups
            .first()
            .map(|group| Choice::App(group.key.to_owned()));
        app.or_else(|| {
            state
                .muted
                .first()
                .map(|app| Choice::Muted(app.key.clone()))
        })
    };
    chosen.filter(there).cloned().or_else(first)
}

impl Notifications {
    /// The page while Windows does not let the list be read: one sentence
    /// and one button.
    fn refused(ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>, problem: ListenError) -> Result<()> {
        let sentence = problem.sentence(cx.lang);
        let button = match problem {
            ListenError::NotAsked => Text::NotificationsAllow,
            ListenError::Denied | ListenError::Unavailable(_) => Text::NotificationsRetry,
        };
        let status = Status::failed(&sentence, "")
            .icon(Icon::Bell, Tone::Tertiary)
            .action(ALLOW, button.get(cx.lang));
        // Broken evenly, so no single word is left on a second line.
        let whole = text::width(ui, &sentence, BODY.strong())?;
        let width = if whole > STATE_WIDTH {
            (whole * ASK_BALANCE).min(STATE_WIDTH)
        } else {
            STATE_WIDTH
        };
        ui.status(
            STATE,
            area.centered(Size::new(width, area.height())),
            status,
        )
    }

    fn list(
        &mut self,
        ui: &mut Ui<'_>,
        area: Rect,
        cx: &Context<'_>,
        state: &NotificationsState<'_>,
    ) -> Result<()> {
        let groups = state.center.groups();
        self.drawn = choice(self.chosen.as_ref(), &groups, state);
        let Some(drawn) = self.drawn.clone() else {
            return empty(ui, area, cx, state);
        };
        let (left, right) = area.split_left(APPS_WIDTH, 2.0 * ZONE_GAP);
        hairline_between(ui, left, right);
        self.draw_apps(ui, left, cx, state, &groups, &drawn)?;
        self.draw_chosen(ui, right, cx, state, &groups, &drawn)
    }
}

/// The square of the switch that hides content, at the lower right.
fn privacy_place(area: Rect) -> Rect {
    let (_, bottom) = area.split_bottom(CONTROL, SPACE);
    bottom.split_right(CONTROL, 0.0).1
}

fn privacy(
    ui: &mut Ui<'_>,
    rect: Rect,
    cx: &Context<'_>,
    state: &NotificationsState<'_>,
) -> Result<()> {
    let hides = state.center.hides_content();
    let does = if hides {
        Text::NotificationsShow
    } else {
        Text::NotificationsHide
    };
    let button = Button::new(does.get(cx.lang)).toggled(hides);
    ui.icon_button(PRIVACY, rect, button, Symbol::Struck(Icon::EyeOff))
}

fn empty(
    ui: &mut Ui<'_>,
    area: Rect,
    cx: &Context<'_>,
    state: &NotificationsState<'_>,
) -> Result<()> {
    let (top, _) = area.split_bottom(CONTROL, SPACE);
    let trouble = state.trouble.map(|trouble| trouble.sentence(cx.lang));
    let hint = Text::NotificationsEmptyHint.get(cx.lang);
    let status = Status::empty(
        Text::NotificationsEmpty.get(cx.lang),
        trouble.as_deref().unwrap_or(hint),
    )
    .icon(Icon::Bell, Tone::Tertiary);
    ui.status(STATE, top, status)?;
    privacy(ui, privacy_place(area), cx, state)
}

impl Page for Notifications {
    fn id(&self) -> PageId {
        PageId::Notifications
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let area = place.area();
        self.drawn = None;
        match cx.models.notifications {
            None => {
                let status = Status::empty(Text::NotificationsEmpty.get(cx.lang), "");
                ui.status(STATE, area, status)
            }
            Some(state) => match state.problem {
                Some(problem) => Self::refused(ui, area, cx, problem),
                None if state.loading => {
                    let title = Text::NotificationsLoading.get(cx.lang);
                    ui.status(STATE, area, Status::loading(title))
                }
                None => self.list(ui, area, cx, &state),
            },
        }
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let (Action::Activate(id), Some(state)) = (action, cx.models.notifications) else {
            return;
        };
        let mut ask = |effect| reply.ask(Effect::Notifications(effect));
        if id == ALLOW {
            if state.problem.is_some() {
                ask(NotificationsEffect::Ask);
            }
        } else if id == PRIVACY {
            let hide = !state.center.hides_content();
            ask(NotificationsEffect::HideContent(hide));
        } else if let Some(app) = Self::tile_of(id, &state) {
            ask(NotificationsEffect::Open(app));
        } else if !self.pick(id, &state) {
            if let Some(effect) = self.about_chosen(id, &state) {
                ask(effect);
            }
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let Loose::Wheel(wheel) = input else {
            return false;
        };
        let over = reply
            .kit
            .frame()
            .scroll_area_at(wheel.at)
            .map(|area| area.id);
        match over {
            Some(APPS_AREA) => wheel.scroll(&mut self.apps, cx),
            Some(LINES_AREA) => wheel.scroll(&mut self.lines, cx),
            _ => false,
        }
    }

    fn hidden(&mut self) {
        self.drawn = None;
        self.revealed = None;
    }
}
