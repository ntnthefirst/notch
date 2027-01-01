//! The switches: one for each tool, with how it stands.

use super::super::context::Context;
use super::super::text;
use super::{AI, AiView, LinkState, ToolLink};
use crate::ai::Tool;
use crate::ai::link::Route;
use crate::geometry::Rect;
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::ai_page::{SWITCH_ROOM, TOOL_ROW};
use crate::theme::kit::{HEADER, SPACE};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Id, Label, Scroll, Tone, Ui};

pub(super) const LIST: Id = AI.child("tools");
const SWITCH: Id = LIST.child("switch");
const NAME: Id = LIST.child("name");
const STATE: Id = LIST.child("state");

pub fn switch_id(tool: Tool) -> Id {
    SWITCH.child(tool.code())
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    area: Rect,
    cx: &Context<'_>,
    model: &AiView,
    scroll: &mut Scroll,
    armed: bool,
) -> Result<()> {
    let header = text::line(ui, text::frame(ui, CAPTION));
    let (head, body) = area.split_top(HEADER.max((header + SPACE).ceil()), 0.0);
    let title = Text::AiLinks.get(cx.lang);
    ui.section_header(head, title)?;
    let name = text::name(ui, BODY);
    let small = text::frame(ui, CAPTION);
    let words = text::line(ui, name) + text::line(ui, small);
    let height = TOOL_ROW.max(words.ceil());
    let length = model.tools.len() as f32 * height;
    ui.scroll_area(LIST, body, title, scroll, length, |ui, content| {
        for (index, link) in model.tools.iter().enumerate() {
            let top = content.top() + index as f32 * height;
            let row = Rect::new(content.left(), top, content.width(), height);
            let (left, switch) = row.split_right(SWITCH_ROOM, SPACE);
            let top = left.top() + (left.height() - words) / 2.0;
            let upper = Rect::new(left.left(), top, left.width(), text::line(ui, name));
            let lower = Rect::new(
                left.left(),
                upper.bottom(),
                left.width(),
                text::line(ui, small),
            );
            let tool = link.tool;
            let label = Label::new(tool.name()).style(name);
            ui.label(upper, label.id(NAME.child(tool.code())))?;
            let state = Label::new(state_word(link, cx.lang))
                .style(small)
                .tone(Tone::Secondary);
            ui.label(lower, state.id(STATE.child(tool.code())))?;
            let called = format!("{} {}", Text::AiLinkName.get(cx.lang), tool.name());
            let on = matches!(link.state, Some(LinkState::On { .. }));
            let off = !armed || !can_switch(link);
            ui.switch(switch_id(tool), switch, &called, on, off)?;
        }
        Ok(())
    })
}

fn can_switch(link: &ToolLink) -> bool {
    !link.busy && matches!(link.state, Some(LinkState::Off | LinkState::On { .. }))
}

fn state_word(link: &ToolLink, lang: Lang) -> &'static str {
    let word = match link.state {
        _ if link.busy => Text::AiStateBusy,
        None => Text::AiStateBusy,
        Some(LinkState::NotFound) => Text::AiStateNotFound,
        Some(LinkState::Off) => Text::AiStateOff,
        Some(LinkState::On { .. }) if link.route == Some(Route::OldAddress) => Text::AiStateStale,
        Some(LinkState::On { hooks: true }) => Text::AiStateOn,
        Some(LinkState::On { hooks: false }) => Text::AiStateNoHooks,
    };
    word.get(lang)
}

/// The tool whose switch `id` is, when it can be switched now.
pub(super) fn switched(id: Id, model: &AiView, armed: bool) -> Option<&ToolLink> {
    let link = model.tools.iter().find(|link| switch_id(link.tool) == id)?;
    (armed && can_switch(link)).then_some(link)
}
