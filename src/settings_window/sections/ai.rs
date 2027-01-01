//! The AI tools that can be linked, with what linking changes, and the
//! address on this PC they talk to.

use super::super::block::{Block, Control, Line, Press, Widget};
use super::super::effect::SettingsEffect;
use super::super::model::ToolState;
use super::super::state::Pending;
use super::{Act, Cx};
use crate::ai::connection::Share;
use crate::ai::link::{Route, takes_address};
use crate::pages::ai::{AiEffect, Connected};
use crate::strings::Text;
use crate::ui::{Emphasis, Id, Tone};

const TOOL: Id = Id::new("settings.ai.tool");
const RELINK: Id = Id::new("settings.ai.relink");
const CONNECT: Id = Id::new("settings.ai.connect");
const ADDRESS: Id = Id::new("settings.ai.address");
const OTHERS: Id = Id::new("settings.ai.others");
const COMMAND: Id = Id::new("settings.ai.command");
const JSON: Id = Id::new("settings.ai.json");
const KEY: Id = Id::new("settings.ai.key");
const SURE: Id = Id::new("settings.ai.sure");
const CANCEL: Id = Id::new("settings.ai.cancel");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let mut blocks = vec![Block::Text {
        key: TOOL.child("note"),
        text: cx.say(Text::PrefsAiNote),
        tone: Tone::Secondary,
    }];
    blocks.extend(cx.model.tools.iter().map(|state| tool(cx, state).into()));
    if let Some(connection) = &cx.model.connection {
        blocks.push(cx.head(Text::PrefsConnection));
        connected(cx, connection, &mut blocks);
    }
    blocks
}

/// Why a linked tool has to be linked again, when it has.
fn old_link(cx: &Cx<'_>, state: &ToolState) -> Option<Text> {
    let on = cx.model.connection.as_ref().is_some_and(|now| now.on);
    match state.route? {
        Route::OldAddress if !on => Some(Text::PrefsToolCutOff),
        Route::OldAddress => Some(Text::PrefsToolOldKey),
        Route::Program if takes_address(state.tool) => Some(Text::PrefsToolProgram),
        Route::Program | Route::Address => None,
    }
}

fn tool(cx: &Cx<'_>, state: &ToolState) -> Line {
    let id = TOOL.child(state.tool.code());
    let line = Line::new(id, state.tool.name());
    let mut widgets = Vec::new();
    let line = match old_link(cx, state) {
        Some(why) => {
            // While the address is off, switching it on is all it takes.
            if why != Text::PrefsToolCutOff {
                let again = Press::new(
                    RELINK.child(state.tool.code()),
                    cx.say(Text::PrefsToolRelink),
                );
                widgets.push(Widget::Press(again.disabled(state.busy)));
            }
            // A link that starts a program still works.
            if state.route == Some(Route::Program) {
                line.note(cx.say(why))
            } else {
                line.warn(cx.say(why))
            }
        }
        None if state.installed || state.linked => line.note(format!(
            "{}: {}",
            cx.say(Text::PrefsChanges),
            state.files.join(", ")
        )),
        None => line.note(cx.say(Text::PrefsNotInstalled)),
    };
    widgets.push(Widget::Switch {
        id,
        name: state.tool.name().to_owned(),
        on: state.linked,
        disabled: state.busy || (!state.installed && !state.linked),
    });
    line.control(Control::Widgets(widgets))
}

fn connected(cx: &Cx<'_>, connection: &Connected, blocks: &mut Vec<Block>) {
    let line = Line::new(CONNECT, cx.say(Text::PrefsConnect));
    let line = if connection.on && connection.url.is_none() {
        line.warn(cx.say(Text::AiNoPort))
    } else {
        line.note(cx.say(Text::PrefsConnectNote))
    };
    blocks.push(line.switch(CONNECT, connection.on, false).into());
    let Some(url) = &connection.url else {
        return;
    };
    blocks.push(
        Line::new(ADDRESS, cx.say(Text::PrefsAddress))
            .note(url.clone())
            .buttons(vec![Press::new(ADDRESS, cx.say(Text::PrefsCopy))])
            .into(),
    );
    blocks.push(
        Line::new(OTHERS, cx.say(Text::PrefsOtherTools))
            .note(cx.say(Text::PrefsOtherToolsNote))
            .buttons(vec![
                Press::new(COMMAND, cx.say(Text::PrefsCopyCommand)),
                Press::new(JSON, cx.say(Text::PrefsCopyJson)),
            ])
            .into(),
    );
    blocks.push(key(cx).into());
}

fn key(cx: &Cx<'_>) -> Line {
    let line = Line::new(KEY, cx.say(Text::PrefsKey));
    if cx.state.pending == Some(Pending::NewKey) {
        return line.warn(cx.say(Text::PrefsKeySure)).buttons(vec![
            Press::new(SURE, cx.say(Text::PrefsYesRenew)).emphasis(Emphasis::Danger),
            Press::new(CANCEL, cx.say(Text::PrefsCancel)).emphasis(Emphasis::Quiet),
        ]);
    }
    line.note(cx.say(Text::PrefsKeyNote))
        .buttons(vec![Press::new(KEY, cx.say(Text::PrefsNewKey))])
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    for state in &act.model.tools {
        let code = state.tool.code();
        if id == TOOL.child(code) {
            act.out.push(SettingsEffect::Ai(if state.linked {
                AiEffect::Unlink(state.tool)
            } else {
                AiEffect::Link(state.tool)
            }));
        } else if id == RELINK.child(code) {
            act.out
                .push(SettingsEffect::Ai(AiEffect::Relink(state.tool)));
        }
    }
    for (button, form) in [
        (ADDRESS, Share::Address),
        (COMMAND, Share::Command),
        (JSON, Share::Json),
    ] {
        if id == button {
            act.out.push(SettingsEffect::Share(form));
        }
    }
    if id == CONNECT {
        let on = act.model.connection.as_ref().is_some_and(|now| now.on);
        act.out.push(SettingsEffect::Ai(AiEffect::Connect(!on)));
    } else if id == KEY {
        act.state.pending = Some(Pending::NewKey);
    } else if id == SURE {
        act.state.pending = None;
        act.out.push(SettingsEffect::Ai(AiEffect::NewKey));
    } else if id == CANCEL {
        act.state.pending = None;
    }
}
