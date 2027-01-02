//! Whether contents show, and the apps that are muted.

use super::super::block::{Block, Line, Press};
use super::{Act, Cx};
use crate::strings::Text;
use crate::ui::{Emphasis, Id, Tone};

const HIDE: Id = Id::new("settings.notifications.hide");
const APP: Id = Id::new("settings.notifications.app");
const UNMUTE: Id = Id::new("settings.notifications.unmute");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let notifications = &cx.model.settings.notifications;
    let mut blocks = vec![
        Line::new(HIDE, cx.say(Text::PrefsHideContent))
            .note(cx.say(Text::PrefsHideContentNote))
            .switch(HIDE, notifications.hide_content, false)
            .into(),
        cx.head(Text::PrefsMuted),
        Block::Text {
            key: APP.child("only"),
            text: cx.say(Text::PrefsOnlyInNotch),
            tone: Tone::Secondary,
        },
    ];
    let muted = &notifications.muted.0;
    if muted.is_empty() {
        blocks.push(Block::Text {
            key: APP.child("none"),
            text: cx.say(Text::PrefsNoMuted),
            tone: Tone::Secondary,
        });
    }
    for (n, app) in muted.iter().enumerate() {
        let button =
            Press::new(UNMUTE.item(n as u64), cx.say(Text::PrefsUnmute)).emphasis(Emphasis::Quiet);
        blocks.push(
            Line::new(APP.item(n as u64), app.name.clone())
                .buttons(vec![button])
                .into(),
        );
    }
    blocks
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    let notifications = &act.model.settings.notifications;
    if id == HIDE {
        let hide = !notifications.hide_content;
        act.change(|s| s.notifications.hide_content = hide);
        return;
    }
    let apps = notifications.muted.0.len();
    if let Some(n) = (0..apps).find(|&n| UNMUTE.item(n as u64) == id) {
        act.change(|s| {
            s.notifications.muted.0.remove(n);
        });
    }
}
