//! What linking a tool would change, before anything is changed.

use super::super::context::Context;
use super::super::text;
use super::{AI, AiEffect, AiView, LinkState};
use crate::ai::Tool;
use crate::geometry::Rect;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::ai_page::{CONFIRM_GAP, CONFIRM_SIDE};
use crate::theme::kit::{CONTROL, SPACE};
use crate::theme::typography::{BODY, CAPTION, TITLE};
use crate::ui::{Button, Id, Label, Scroll, Tone, Ui};

pub(super) const BODY_ID: Id = AI.child("confirm");
pub const LINK: Id = AI.child("link");
pub(super) const CANCEL: Id = AI.child("cancel");
const PART: Id = AI.child("confirm-part");

/// The most lines one part of the text runs to.
const PART_LINES: u32 = 8;

/// One piece of the text: its words, how they are set and the space
/// above them.
struct Part<'a> {
    words: &'a str,
    style: crate::theme::TextStyle,
    tone: Tone,
    gap: f32,
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    area: Rect,
    cx: &Context<'_>,
    model: &AiView,
    scroll: &mut Scroll,
    (tool, armed): (Tool, bool),
) -> Result<()> {
    let lang = cx.lang;
    let (words, side) = area.split_right(CONFIRM_SIDE, CONFIRM_GAP);
    let title = format!("{} {}", Text::AiConfirmTitle.get(lang), tool.name());
    let small = text::frame(ui, CAPTION);
    let changes = model.tool(tool).map_or(&[][..], |link| &link.changes);
    let mut parts = vec![Part {
        words: &title,
        style: text::name(ui, TITLE),
        tone: Tone::Primary,
        gap: 0.0,
    }];
    for change in changes {
        parts.push(Part {
            words: change.what.get(lang),
            style: BODY,
            tone: Tone::Primary,
            gap: SPACE,
        });
        parts.push(Part {
            words: &change.file,
            style: small,
            tone: Tone::Secondary,
            gap: 0.0,
        });
    }
    parts.push(Part {
        words: Text::AiBackupNote.get(lang),
        style: small,
        tone: Tone::Tertiary,
        gap: SPACE,
    });
    body(ui, words, &title, &parts, scroll)?;
    let (rest, link) = side.split_bottom(CONTROL, SPACE);
    let (_, cancel) = rest.split_bottom(CONTROL, 0.0);
    ui.button(CANCEL, cancel, Button::new(Text::AiCancel.get(lang)))?;
    let can = armed && !changes.is_empty();
    let button = Button::new(Text::AiDoLink.get(lang))
        .primary()
        .disabled(!can);
    ui.button(LINK, link, button)
}

fn body(
    ui: &mut Ui<'_>,
    area: Rect,
    name: &str,
    parts: &[Part<'_>],
    scroll: &mut Scroll,
) -> Result<()> {
    let mut lines = Vec::with_capacity(parts.len());
    let mut length = 0.0;
    for part in parts {
        let count = text::lines(ui, part.words, part.style, area.width(), PART_LINES)?;
        lines.push(count);
        length += part.gap + count as f32 * text::line(ui, part.style);
    }
    ui.scroll_area(BODY_ID, area, name, scroll, length, |ui, content| {
        let mut top = content.top();
        for (index, (part, count)) in parts.iter().zip(&lines).enumerate() {
            top += part.gap;
            let height = *count as f32 * text::line(ui, part.style);
            let rect = Rect::new(content.left(), top, content.width(), height);
            let label = Label::new(part.words).style(part.style).tone(part.tone);
            ui.label(rect, label.lines(*count).id(PART.item(index as u64)))?;
            top += height;
        }
        Ok(())
    })
}

/// Whether the press on `id` closes this view, and what it asks for.
pub(super) fn act(id: Id, tool: Tool, model: &AiView, armed: bool) -> (bool, Option<AiEffect>) {
    if id == CANCEL {
        return (true, None);
    }
    let off = model
        .tool(tool)
        .is_some_and(|link| !link.busy && link.state == Some(LinkState::Off));
    if id == LINK && armed && off {
        return (true, Some(AiEffect::Link(tool)));
    }
    (false, None)
}
