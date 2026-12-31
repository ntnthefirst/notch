//! The left zone of the calls page: which call is going on, how long, and
//! the way back to it.

use super::super::context::Context;
use super::super::format;
use super::super::layout::{Row, stack};
use super::super::text;
use super::CALLS;
use crate::calls::Call;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::render::text::TextAlign;
use crate::strings::Text;
use crate::theme::TextStyle;
use crate::theme::calls::{ABOUT_GAP, MARK, TROUBLE_LINES};
use crate::theme::clock::SECOND_MS;
use crate::theme::kit::{CONTROL, SPACE};
use crate::theme::typography::{BODY, CAPTION, DISPLAY, HEADLINE, TITLE};
use crate::ui::Rolling;
use crate::ui::{Button, Id, Label, Status, Tone, Ui};

const NONE: Id = CALLS.child("none");
const LABEL: Id = CALLS.child("label");
pub(super) const DURATION: Id = CALLS.child("duration");
pub(super) const APP: Id = CALLS.child("app");
pub(super) const TROUBLE: Id = CALLS.child("trouble");
pub(super) const RETURN: Id = CALLS.child("return");

pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    cx: &Context<'_>,
    duration: &mut Option<Rolling>,
) -> Result<()> {
    let trouble = cx
        .models
        .calls
        .trouble
        .map(|trouble| trouble.sentence(cx.lang));
    match cx.models.call {
        Some(call) => going(ui, zone, cx, call, duration, trouble.as_deref()),
        None => {
            *duration = None;
            // The sentence is too long for a title in a zone this narrow.
            let status = match trouble.as_deref() {
                Some(sentence) => Status::failed(Text::CallsUnknown.get(cx.lang), sentence)
                    .icon(Icon::Warning, Tone::Warning),
                None => Status::empty(
                    Text::CallsNone.get(cx.lang),
                    Text::CallsNoneHint.get(cx.lang),
                )
                .icon(Icon::Call, Tone::Tertiary),
            };
            ui.status(NONE, zone, status)
        }
    }
}

/// The mark of a call, with what it is beside it.
fn heading(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>, style: TextStyle) -> Result<()> {
    let (mark, words) = rect.split_left(MARK, ABOUT_GAP);
    let square = mark.centered(Size::new(MARK, MARK));
    ui.icon(square, Icon::Call, Style::Filled, Tone::Positive)?;
    let heading = Label::new(Text::TileCall.get(cx.lang))
        .style(style)
        .tone(Tone::Secondary)
        .id(LABEL);
    ui.label(words, heading)?;
    Ok(())
}

/// The size of the duration. With something to report there is only `room`
/// for it, and a figure that would push the name of the app out of the zone
/// gives way to a smaller one.
fn figure_style(
    ui: &mut Ui<'_>,
    elapsed: &str,
    width: f32,
    room: Option<f32>,
) -> Result<TextStyle> {
    let mut styles = [DISPLAY, HEADLINE, TITLE].map(|style| text::name(ui, style).tabular());
    if room.is_some_and(|room| text::line(ui, styles[0]) > room) {
        styles = [styles[2]; 3];
    }
    text::fitting(ui, elapsed, styles, width)
}

/// What went wrong, under the call.
fn warning(
    ui: &mut Ui<'_>,
    rect: Rect,
    sentence: &str,
    style: TextStyle,
    lines: u32,
) -> Result<()> {
    let warning = Label::new(sentence)
        .style(style)
        .tone(Tone::Warning)
        .lines(lines)
        .id(TROUBLE);
    ui.label(rect, warning)?;
    Ok(())
}

/// How many lines the sentence about what went wrong takes in the `room`
/// under the figure, and the row it makes.
fn trouble_lines(
    ui: &mut Ui<'_>,
    trouble: Option<&str>,
    style: TextStyle,
    width: f32,
    room: f32,
) -> Result<(u32, Row)> {
    let Some(sentence) = trouble else {
        return Ok((0, Row::NONE));
    };
    let most = (room / text::line(ui, style)).floor().max(1.0) as u32;
    let lines = text::lines(ui, sentence, style, width, most.min(TROUBLE_LINES))?;
    let height = lines as f32 * text::line(ui, style);
    Ok((lines, Row::new(height, ABOUT_GAP, 1)))
}

fn going(
    ui: &mut Ui<'_>,
    zone: Rect,
    cx: &Context<'_>,
    call: &Call,
    duration: &mut Option<Rolling>,
    trouble: Option<&str>,
) -> Result<()> {
    let (top, bottom) = zone.split_bottom(CONTROL, SPACE);
    let back = Text::CallReturn.get(cx.lang);
    let width = ui.button_width(back)?.min(zone.width());
    let button = Rect::new(bottom.left(), bottom.top(), width, bottom.height());
    ui.button(RETURN, button, Button::new(back).primary())?;

    let elapsed = format::elapsed(cx.wall.unix_ms.saturating_sub(call.since_unix_ms));
    let rolling = duration.get_or_insert_with(|| Rolling::new(&elapsed));
    rolling.set(&elapsed, cx.env.now, cx.env.pace);
    ui.wake_at(cx.next_tick(SECOND_MS));

    let label = text::frame(ui, CAPTION);
    let app = text::name(ui, BODY.strong());
    let small = text::name(ui, CAPTION);
    let beside = text::line(ui, app) + ABOUT_GAP + 2.0 * text::line(ui, small);
    let room = trouble.map(|_| top.height() - beside);
    let figure = figure_style(ui, &elapsed, zone.width(), room)?;
    let room = top.height() - text::line(ui, figure) - ABOUT_GAP;
    let (lines, trouble_row) = trouble_lines(ui, trouble, small, zone.width(), room)?;
    let rows = [
        Row::new(text::line(ui, label).max(MARK), 0.0, 3),
        Row::new(text::line(ui, figure), ABOUT_GAP, 0),
        Row::new(text::line(ui, app), 0.0, 2),
        trouble_row,
    ];
    let [mark_row, figure_row, app_row, trouble_row] = stack(top, rows);
    if let Some(rect) = mark_row {
        heading(ui, rect, cx, label)?;
    }
    if let Some(rect) = figure_row {
        ui.number(
            DURATION,
            rect,
            rolling,
            figure,
            Tone::Primary,
            TextAlign::Start,
        )?;
    }
    if let Some(rect) = app_row {
        ui.label(rect, Label::new(call.app.name()).style(app).id(APP))?;
    }
    if let (Some(rect), Some(sentence)) = (trouble_row, trouble) {
        warning(ui, rect, sentence, small, lines)?;
    }
    Ok(())
}
