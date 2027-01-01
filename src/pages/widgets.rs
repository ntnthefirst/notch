//! The widgets page: the cards of the user's widgets side by side, as
//! many to a screen as fit, and a gallery of the ones that come with the
//! app. A widget is data that this page draws with its own parts; nothing
//! in it can do more than open a link, report a name or tick a box.

mod body;
mod card;
mod effects;
mod form;
mod gallery;
mod remove;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

pub use effects::{Values, WidgetsEffect};

use std::ops::Range;

use super::context::Context;
use super::effect::{Effect, Link, Reply};
use super::input::{Loose, Wheel};
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::clock::MINUTE_MS;
use crate::theme::kit::SPACE;
use crate::theme::media::WHEEL_NOTCH;
use crate::theme::widgets::{CARD_GAP, NAV};
use crate::ui::{Action, Button, Id, Key, Status, Tone, Ui};
use crate::widgets::board::Board;
use crate::widgets::layout::{HitAction, View, layout};
use crate::widgets::model::{Size, WidgetId};
use form::Form;

/// Every element of the page is named under this.
const WIDGETS: Id = Id::new("widgets");
const PREVIOUS: Id = WIDGETS.child("previous");
const NEXT: Id = WIDGETS.child("next");
const GALLERY: Id = WIDGETS.child("gallery");
const BACK: Id = WIDGETS.child("back");
const PICK: Id = WIDGETS.child("pick");
const STATE: Id = WIDGETS.child("state");
const TIDY: Id = WIDGETS.child("tidy");

/// What the page shows.
#[derive(Default)]
enum Mode {
    #[default]
    Cards,
    Gallery,
    /// Taking widgets away. The file that waits for a second press.
    Remove(Option<String>),
    /// The parameters of a shipped widget, before it is added.
    Form(Box<Form>),
}

/// Something on a card that was drawn and can be used.
struct Target {
    element: Id,
    widget: WidgetId,
    action: HitAction,
}

/// The widgets page. It keeps which screen of cards shows, how far the
/// wheel has turned towards the next one, and what was drawn to click.
#[derive(Default)]
pub struct Widgets {
    mode: Mode,
    screen: usize,
    screens: usize,
    wheel: i32,
    targets: Vec<Target>,
}

/// The cards and broken files of a board, as one row.
fn widths(board: &Board) -> impl Iterator<Item = f32> + '_ {
    let cards = board.cards.iter().map(|card| card.widget.size);
    let broken = board.broken.iter().map(|_| Size::Medium);
    cards.chain(broken).map(|size| size.card().width)
}

/// Which of the items stand on each screen of `room` wide: as many as fit,
/// in their order.
fn screens(widths: impl Iterator<Item = f32>, room: f32) -> Vec<Range<usize>> {
    let mut screens: Vec<Range<usize>> = Vec::new();
    let mut used = 0.0;
    for (index, width) in widths.enumerate() {
        match screens.last_mut() {
            Some(screen) if used + CARD_GAP + width <= room => {
                screen.end = index + 1;
                used += CARD_GAP + width;
            }
            _ => {
                screens.push(index..index + 1);
                used = width;
            }
        }
    }
    screens
}

impl Widgets {
    fn draw_cards(
        &mut self,
        ui: &mut Ui<'_>,
        area: Rect,
        board: &Board,
        cx: &Context<'_>,
    ) -> Result<()> {
        let (row, column) = area.split_right(NAV, 0.0);
        let screens = screens(widths(board), row.width());
        self.screens = screens.len();
        self.screen = self.screen.min(self.screens.saturating_sub(1));
        let Some(screen) = screens.get(self.screen) else {
            return Ok(());
        };
        let mut left = row.left();
        for index in screen.clone() {
            let Some(width) = widths(board).nth(index) else {
                break;
            };
            let place = Rect::new(left, row.top(), width, row.height());
            match board.cards.get(index) {
                Some(card) => card::draw(ui, place, card, cx, &mut self.targets)?,
                None => {
                    if let Some(broken) = board.broken.get(index - board.cards.len()) {
                        card::draw_broken(ui, place, broken, cx.lang)?;
                    }
                }
            }
            left += width + CARD_GAP;
        }
        self.draw_column(ui, column, cx)
    }

    /// The buttons beside the cards: to the screen before and after, and
    /// to the gallery.
    fn draw_column(&self, ui: &mut Ui<'_>, column: Rect, cx: &Context<'_>) -> Result<()> {
        self.draw_steps(ui, column, cx)?;
        let add = Button::new(Text::WidgetsAdd.get(cx.lang)).quiet();
        let square = Rect::new(column.left(), column.bottom() - NAV, NAV, NAV);
        ui.icon_button(GALLERY, square, add, Icon::Add)
    }

    /// The buttons to the screen before and after, when there is one.
    fn draw_steps(&self, ui: &mut Ui<'_>, column: Rect, cx: &Context<'_>) -> Result<()> {
        let square = |top: f32| Rect::new(column.left(), top, NAV, NAV);
        if self.screens > 1 {
            let place = format!("{}/{}", self.screen + 1, self.screens);
            let previous = format!("{} ({place})", Text::WidgetsPrevious.get(cx.lang));
            let next = format!("{} ({place})", Text::WidgetsNext.get(cx.lang));
            let button = Button::new(&previous).quiet().disabled(self.screen == 0);
            ui.icon_button(PREVIOUS, square(column.top()), button, Icon::ChevronUp)?;
            let button = Button::new(&next)
                .quiet()
                .disabled(self.screen + 1 == self.screens);
            let below = square(column.top() + NAV + SPACE);
            ui.icon_button(NEXT, below, button, Icon::ChevronDown)?;
        }
        Ok(())
    }

    /// A step to another screen of cards. Returns whether there is more
    /// than one screen to step between.
    fn step(&mut self, by: isize) -> bool {
        let last = self.screens.saturating_sub(1);
        self.screen = self.screen.saturating_add_signed(by).min(last);
        last > 0
    }

    fn turn(&mut self, wheel: Wheel) -> bool {
        let cards = matches!(self.mode, Mode::Cards | Mode::Remove(_));
        if wheel.dy == 0 || wheel.is_sideways() || !cards {
            return false;
        }
        self.wheel += wheel.dy;
        if self.wheel.abs() < WHEEL_NOTCH {
            return self.screens > 1;
        }
        let by = if self.wheel > 0 { -1 } else { 1 };
        self.wheel = 0;
        self.step(by)
    }

    /// Asks for what the user chose on a card, when the widget still has
    /// it: its file may have changed since it was drawn.
    fn choose(&self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Some(target) = self.targets.iter().find(|target| target.element == id) else {
            return;
        };
        let Some(card) = cx.models.widgets.and_then(|b| b.card(&target.widget)) else {
            return;
        };
        let view = View {
            data: card.data.as_ref(),
            ticks: &card.ticks,
            lang: cx.lang,
            fahrenheit: cx.regional.fahrenheit,
        };
        let mut hits = layout(&card.widget, &view).hits.into_iter();
        if !hits.any(|hit| hit.action == target.action) {
            return;
        }
        let widget = target.widget.clone();
        let effect = match &target.action {
            HitAction::Open(url) => Link::parse(url.as_str()).map(Effect::OpenLink),
            HitAction::Report(action) => Some(Effect::Widgets(WidgetsEffect::Report {
                widget,
                action: action.clone(),
            })),
            HitAction::Toggle(check) => Some(Effect::Widgets(WidgetsEffect::Tick {
                widget,
                check: check.clone(),
            })),
        };
        if let Some(effect) = effect {
            reply.ask(effect);
        }
    }
}

impl Page for Widgets {
    fn id(&self) -> PageId {
        PageId::Widgets
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        self.targets.clear();
        let area = place.area();
        let Some(board) = cx.models.widgets else {
            let loading = Status::loading(Text::WidgetsLoading.get(cx.lang));
            return ui.status(STATE, area, loading);
        };
        if board.cards.iter().any(|card| card.trouble.is_some()) {
            // How old it is changes by the minute.
            ui.wake_at(cx.next_tick(MINUTE_MS));
        }
        // With the last one gone there is nothing left to take away.
        if matches!(self.mode, Mode::Remove(_)) && board.is_empty() {
            self.mode = Mode::Cards;
        }
        match &mut self.mode {
            Mode::Gallery => gallery::draw(ui, area, board, cx),
            Mode::Form(form) => form.draw(ui, area, cx),
            Mode::Remove(_) => self.draw_removal(ui, area, board, cx),
            Mode::Cards if board.is_empty() => {
                let empty = Status::empty(
                    Text::WidgetsEmpty.get(cx.lang),
                    Text::WidgetsEmptyHint.get(cx.lang),
                )
                .icon(Icon::Widgets, Tone::Tertiary)
                .action(PICK, Text::WidgetsPick.get(cx.lang));
                ui.status(STATE, area, empty)
            }
            Mode::Cards => self.draw_cards(ui, area, board, cx),
        }
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        if let Action::Point { id, pointed } = action {
            if let Mode::Form(form) = &mut self.mode {
                form.point(id, pointed, reply);
            }
            return;
        }
        let Action::Activate(id) = action else {
            return;
        };
        match &mut self.mode {
            Mode::Gallery if id == BACK => self.mode = Mode::Cards,
            Mode::Gallery if id == TIDY => {
                self.mode = Mode::Remove(None);
                self.screen = 0;
            }
            Mode::Gallery => {
                if let Some(form) = gallery::act(id, cx, reply) {
                    self.mode = Mode::Form(Box::new(form));
                }
            }
            Mode::Remove(_) => self.remove_act(id, cx, reply),
            Mode::Form(form) => {
                if form.act(id, cx, reply) {
                    self.mode = Mode::Gallery;
                }
            }
            Mode::Cards => match id {
                PREVIOUS => {
                    self.step(-1);
                }
                NEXT => {
                    self.step(1);
                }
                GALLERY | PICK => self.mode = Mode::Gallery,
                _ => self.choose(id, cx, reply),
            },
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match (&mut self.mode, input) {
            (Mode::Form(form), input) => {
                let (used, done) = form.loose(input, cx, reply);
                if done {
                    self.mode = Mode::Gallery;
                }
                used
            }
            (_, Loose::Wheel(wheel)) => self.turn(wheel),
            (Mode::Gallery | Mode::Remove(_), Loose::Key(stroke)) if stroke.key == Key::Escape => {
                self.mode = Mode::Cards;
                true
            }
            (Mode::Cards | Mode::Remove(_), Loose::Key(stroke)) => match stroke.key {
                Key::Up => self.step(-1),
                Key::Down => self.step(1),
                _ => false,
            },
            _ => false,
        }
    }

    fn hidden(&mut self) {
        self.targets = Vec::new();
        // A press long ago does not count as the first of two.
        if let Mode::Remove(sure) = &mut self.mode {
            *sure = None;
        }
    }

    fn text_of<'a>(&'a self, id: Id, _: &Context<'a>) -> Option<&'a str> {
        match &self.mode {
            Mode::Form(form) => form.text_of(id),
            Mode::Cards | Mode::Gallery | Mode::Remove(_) => None,
        }
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        Wants::NONE.with(Want::Widgets)
    }
}

#[cfg(test)]
mod packing_tests {
    use super::*;

    #[test]
    fn cards_fill_a_screen_in_their_order() {
        let of = |widths: &[f32]| screens(widths.iter().copied(), 664.0);
        assert!(of(&[]).is_empty());
        assert_eq!(of(&[160.0; 4]), Vec::from_iter(std::iter::once(0..4)));
        assert_eq!(of(&[160.0; 5]), [0..4, 4..5]);
        assert_eq!(of(&[328.0, 328.0, 160.0]), [0..2, 2..3]);
        assert_eq!(of(&[496.0, 160.0, 496.0]), [0..2, 2..3]);
        // Something wider than a screen still gets one.
        assert_eq!(of(&[800.0, 160.0]), [0..1, 1..2]);
    }
}
