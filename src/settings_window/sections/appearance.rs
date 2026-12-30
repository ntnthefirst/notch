//! How the panel looks.

use super::super::block::{Block, Control, Line};
use super::general::index;
use super::{Act, Cx, segment};
use crate::settings::appearance::Surface;
use crate::strings::Text;
use crate::ui::{Id, Tone};

const SURFACE: Id = Id::new("settings.surface");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let surface = Control::Choice {
        id: SURFACE,
        labels: [Text::PrefsAutomatic, Text::PrefsGlass, Text::PrefsSolid]
            .map(|text| cx.say(text))
            .to_vec(),
        chosen: index(&Surface::ALL, cx.model.settings.appearance.surface),
    };
    vec![
        Line::new(SURFACE, cx.say(Text::PrefsSurface))
            .note(cx.say(Text::PrefsSurfaceNote))
            .control(surface)
            .into(),
        Block::Text {
            key: SURFACE.child("follows"),
            text: cx.say(Text::PrefsFollowsWindows),
            tone: Tone::Tertiary,
        },
    ]
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    if let Some(n) = segment(id, SURFACE, Surface::ALL.len()) {
        act.change(|s| s.appearance.surface = Surface::ALL[n]);
    }
}
