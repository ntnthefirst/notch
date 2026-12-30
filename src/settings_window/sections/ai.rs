//! The AI tools that can be linked, with what linking changes.

use super::super::block::{Block, Line};
use super::super::effect::SettingsEffect;
use super::{Act, Cx};
use crate::strings::Text;
use crate::ui::{Id, Tone};

const TOOL: Id = Id::new("settings.ai.tool");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let mut blocks = vec![Block::Text {
        key: TOOL.child("note"),
        text: cx.say(Text::PrefsAiNote),
        tone: Tone::Secondary,
    }];
    for state in &cx.model.tools {
        let id = TOOL.child(state.tool.code());
        let note = if state.installed || state.linked {
            format!("{}: {}", cx.say(Text::PrefsChanges), state.files.join(", "))
        } else {
            cx.say(Text::PrefsNotInstalled)
        };
        let disabled = state.busy || (!state.installed && !state.linked);
        blocks.push(
            Line::new(id, state.tool.name())
                .note(note)
                .switch(id, state.linked, disabled)
                .into(),
        );
    }
    blocks
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    for state in &act.model.tools {
        if id == TOOL.child(state.tool.code()) {
            act.out.push(if state.linked {
                SettingsEffect::Unlink(state.tool)
            } else {
                SettingsEffect::Link(state.tool)
            });
        }
    }
}
