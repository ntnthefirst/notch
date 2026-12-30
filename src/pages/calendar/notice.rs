//! What the page tells for a moment under the agenda: the way back after
//! something was deleted, or why a change was not kept.

use super::CALENDAR;
use super::model::Notice;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::pages::{Context, text};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::calendar_page::{NOTICE_GAP, NOTICE_ICON};
use crate::theme::kit::CONTROL;
use crate::theme::typography::CAPTION;
use crate::ui::{Button, Id, Label, Tone, Ui};

const NOTICE: Id = CALENDAR.child("notice");
pub const UNDO: Id = NOTICE.child("undo");
const LINES: u32 = 2;

/// How high the notice is in a place of `width`.
pub(super) fn height(ui: &Ui<'_>) -> f32 {
    text::line(ui, CAPTION).max(CONTROL)
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    rect: Rect,
    cx: &Context<'_>,
    notice: &Notice<'_>,
) -> Result<()> {
    let (mark, rest) = rect.split_left(NOTICE_ICON, NOTICE_GAP);
    let mark = mark.centered(Size::new(NOTICE_ICON, NOTICE_ICON));
    let (icon, tone) = match notice {
        Notice::Deleted(_) => (Icon::Delete, Tone::Tertiary),
        Notice::Trouble(_) => (Icon::Warning, Tone::Warning),
    };
    ui.icon(mark, icon, Style::Outline, tone)?;
    let label = |ui: &mut Ui<'_>, rect: Rect, words: &str, most: u32| {
        let line = text::line(ui, CAPTION);
        let fits = (rect.height() / line).floor().max(1.0) as u32;
        let lines = text::lines(ui, words, CAPTION, rect.width(), most.min(fits))?;
        let place = rect.centered(Size::new(rect.width(), lines as f32 * line));
        let label = Label::new(words).style(CAPTION).tone(Tone::Secondary);
        ui.label(place, label.lines(lines).id(NOTICE)).map(|_| ())
    };
    match notice {
        Notice::Trouble(sentence) => label(ui, rest, sentence, LINES),
        Notice::Deleted(title) => {
            let undo = Text::EventUndo.get(cx.lang);
            let width = ui.button_width(undo)?;
            let (words, button) = rest.split_right(width, NOTICE_GAP);
            let title = match title.trim() {
                "" => Text::EventUntitled.get(cx.lang),
                title => title,
            };
            let told = format!("{} {title}", Text::EventDeleted.get(cx.lang));
            label(ui, words, &told, 1)?;
            let top = button.top() + (button.height() - CONTROL) / 2.0;
            let button = Rect::new(button.left(), top, width, CONTROL);
            ui.button(UNDO, button, Button::new(undo))
        }
    }
}
