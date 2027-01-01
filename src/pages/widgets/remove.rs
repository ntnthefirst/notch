//! Taking widgets away: every card and every broken file with one button,
//! which asks once more. The file goes to the trash of the widgets folder.

use super::{GALLERY, NEXT, PREVIOUS, WIDGETS, Widgets, WidgetsEffect, screens, widths};
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::pages::context::Context;
use crate::pages::effect::{Effect, Reply};
use crate::pages::text;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, SPACE, SPACE_TIGHT};
use crate::theme::typography::{BODY, CAPTION};
use crate::theme::widgets::{
    CARD_CORNER, CARD_GAP, CARD_PADDING, CARD_PADDING_BLOCK, GALLERY_NAME_LINES, NAV,
};
use crate::ui::{Button, Id, Label, Role, Tone, Ui};
use crate::widgets::board::Board;

use super::Mode;

/// The file and the title of every item on the board, in the order shown.
fn items<'a>(board: &'a Board, cx: &Context<'_>) -> impl Iterator<Item = (String, String)> + 'a {
    let lang = cx.lang;
    let cards = board.cards.iter().map(move |card| {
        let title = card.widget.title.render(card.data.as_ref(), lang).text;
        (format!("{}.json", card.widget.id.as_str()), title)
    });
    let broken = board.broken.iter();
    cards.chain(broken.map(|broken| (broken.file.clone(), broken.file.clone())))
}

fn button_id(file: &str) -> Id {
    WIDGETS.child("remove").child(file)
}

impl Widgets {
    pub(super) fn draw_removal(
        &mut self,
        ui: &mut Ui<'_>,
        area: Rect,
        board: &Board,
        cx: &Context<'_>,
    ) -> Result<()> {
        let (row, column) = area.split_right(NAV, 0.0);
        let row = match &board.problem {
            Some(problem) => {
                let style = text::frame(ui, CAPTION);
                let (row, foot) = row.split_bottom(text::line(ui, style), SPACE_TIGHT);
                let label = Label::new(problem).style(style).tone(Tone::Negative);
                ui.label(foot, label.id(WIDGETS.child("problem")))?;
                row
            }
            None => row,
        };
        let screens = screens(widths(board), row.width());
        self.screens = screens.len();
        self.screen = self.screen.min(self.screens.saturating_sub(1));
        let Some(screen) = screens.get(self.screen) else {
            return Ok(());
        };
        let sure = match &self.mode {
            Mode::Remove(sure) => sure.as_deref(),
            _ => None,
        };
        let mut left = row.left();
        let shown = items(board, cx).zip(widths(board));
        for ((file, title), width) in shown.skip(screen.start).take(screen.len()) {
            let place = Rect::new(left, row.top(), width, row.height());
            tile(ui, place, (&file, &title), sure == Some(file.as_str()), cx)?;
            left += width + CARD_GAP;
        }
        self.draw_steps(ui, column, cx)?;
        let back = Button::new(Text::WidgetsBack.get(cx.lang)).quiet();
        let below = Rect::new(column.left(), column.bottom() - NAV, NAV, NAV);
        ui.icon_button(GALLERY, below, back, Icon::Close)
    }

    /// A button in the removal view was used.
    pub(super) fn remove_act(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) {
        match id {
            PREVIOUS => {
                self.step(-1);
            }
            NEXT => {
                self.step(1);
            }
            GALLERY => self.mode = Mode::Cards,
            _ => {
                let Some(board) = cx.models.widgets else {
                    return;
                };
                let found = items(board, cx).find(|(file, _)| button_id(file) == id);
                let Mode::Remove(sure) = &mut self.mode else {
                    return;
                };
                match found {
                    Some((file, _)) if sure.as_deref() == Some(file.as_str()) => {
                        *sure = None;
                        reply.ask(Effect::Widgets(WidgetsEffect::Discard(file)));
                    }
                    found => *sure = found.map(|(file, _)| file),
                }
            }
        }
    }
}

fn tile(
    ui: &mut Ui<'_>,
    rect: Rect,
    (file, title): (&str, &str),
    sure: bool,
    cx: &Context<'_>,
) -> Result<()> {
    let rect = ui.snap_rect(rect);
    let palette = ui.palette();
    ui.painter()
        .fill_rounded(rect, CARD_CORNER, palette.surface);
    let line = ui.hairline();
    ui.painter()
        .stroke_rounded(rect.grown(-line / 2.0), CARD_CORNER, line, palette.rim);
    let inner = Rect::new(
        rect.left() + CARD_PADDING,
        rect.top() + CARD_PADDING_BLOCK,
        rect.width() - 2.0 * CARD_PADDING,
        rect.height() - 2.0 * CARD_PADDING_BLOCK,
    );
    let (above, button) = inner.split_bottom(CONTROL, SPACE);
    let id = button_id(file);
    ui.group(id.child("group"), Role::Group, rect, title, |ui| {
        let style = text::name(ui, BODY.strong());
        let lines = text::lines(ui, title, style, above.width(), GALLERY_NAME_LINES)?;
        let (named, _) = above.split_top(lines as f32 * text::line(ui, style), 0.0);
        let label = Label::new(title).style(style).lines(lines);
        ui.label(named, label.id(id.child("name")))?;
        let word = if sure {
            Text::WidgetsRemoveSure
        } else {
            Text::WidgetsRemoveThis
        };
        let full = format!("{}: {title}", word.get(cx.lang));
        let plain = Button::new(word.get(cx.lang)).detail(&full);
        let plain = if sure { plain.danger() } else { plain.quiet() };
        ui.button(id, button, plain)
    })
}
