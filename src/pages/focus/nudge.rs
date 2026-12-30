//! The hint that a distracting app has had the user for a while. It takes
//! the middle of the focus view, and it only asks: nothing is blocked or
//! closed.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::layout::{Row, stack};
use super::super::text;
use super::parts;
use super::{FOCUS, FocusBoard, FocusEffect};
use crate::focus::Nudge;
use crate::geometry::{Rect, Size};
use crate::media::source;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::focus::{APP_TILE, GROUP_GAP, MARK_GAP};
use crate::theme::kit::CONTROL;
use crate::theme::typography::BODY;
use crate::ui::{Button, Id, Label, Tone, Ui};

const HINT: Id = FOCUS.child("nudge");
pub(super) const QUESTION: Id = HINT.child("question");
pub(super) const APP: Id = HINT.child("app");
pub(super) const BACK: Id = HINT.child("back");
pub(super) const IGNORE: Id = HINT.child("ignore");

/// The hint: the app first, then the question, and two ways to answer.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    row: Rect,
    cx: &Context<'_>,
    nudge: &Nudge,
    board: &FocusBoard,
) -> Result<()> {
    let style = text::name(ui, BODY);
    let line = text::line(ui, style);
    let (above, _) = zone.split_bottom(CONTROL, GROUP_GAP);
    let rows = [
        Row::new(line.max(APP_TILE), 0.0, 1),
        Row::new(line, GROUP_GAP, 0),
    ];
    let [app, question] = stack(above, rows);
    if let Some(rect) = app {
        let (mark, name) = rect.split_left(APP_TILE, MARK_GAP);
        parts::tile(ui, mark, board.nudge_tile.as_ref())?;
        let words = source::name(&nudge.app);
        let name = name.centered(Size::new(name.width(), line));
        ui.label(name, Label::new(&words).style(style).id(APP))?;
    }
    if let Some(rect) = question {
        let label = Label::new(Nudge::TEXT.get(cx.lang))
            .style(style)
            .tone(Tone::Secondary)
            .id(QUESTION);
        ui.label(rect, label)?;
    }
    let back = Button::new(Text::FocusBack.get(cx.lang));
    let ignore = Button::new(Text::FocusIgnore.get(cx.lang)).quiet();
    match board.back {
        Some(_) => parts::buttons(ui, row, &[(BACK, back), (IGNORE, ignore)]),
        None => parts::buttons(ui, row, &[(IGNORE, ignore)]),
    }
}

/// One of the two answers to a hint, while it is still there. Returns
/// whether `id` was one of them.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    if id != BACK && id != IGNORE {
        return false;
    }
    let board = cx.models.focus_board;
    let Some(board) = board.filter(|board| board.nudge.is_some()) else {
        return true;
    };
    if id == BACK {
        let Some(window) = board.back else {
            return true;
        };
        reply.ask(Effect::ShowApp(window));
    }
    reply.ask(Effect::Focus(FocusEffect::IgnoreNudge));
    true
}
