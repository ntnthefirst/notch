//! How the panel looks.

use super::super::block::{Block, Control, Line};
use super::{Act, Cx, segment};
use crate::look::Obstacle;
use crate::settings::appearance::Surface;
use crate::strings::Text;
use crate::ui::{Id, Tone};

const SURFACE: Id = Id::new("settings.surface");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let surface = Control::Choice {
        id: SURFACE,
        labels: [Text::PrefsAutomatic, Text::PrefsSolid]
            .map(|text| cx.say(text))
            .to_vec(),
        // Glass does what automatic does, so a choice of it reads as that.
        chosen: usize::from(cx.model.settings.appearance.surface == Surface::Solid),
    };
    let mut blocks = vec![
        Line::new(SURFACE, cx.say(Text::PrefsSurface))
            .note(cx.say(Text::PrefsSurfaceNote))
            .control(surface)
            .into(),
        Block::Text {
            key: SURFACE.child("follows"),
            text: cx.say(Text::PrefsFollowsWindows),
            tone: Tone::Tertiary,
        },
    ];
    if let Some(why) = cx.model.glass {
        blocks.push(Block::Text {
            key: SURFACE.child("why"),
            text: cx.say(reason(why)),
            tone: Tone::Secondary,
        });
    }
    blocks
}

const fn reason(why: Obstacle) -> Text {
    match why {
        Obstacle::Unknown => Text::PrefsNoGlassUnknown,
        Obstacle::TransparencyOff => Text::PrefsNoGlassTransparency,
        Obstacle::BatterySaver => Text::PrefsNoGlassSaver,
        Obstacle::Contrast => Text::PrefsNoGlassContrast,
        Obstacle::Remote => Text::PrefsNoGlassRemote,
        Obstacle::OldWindows => Text::PrefsNoGlassOld,
        Obstacle::Failed => Text::PrefsNoGlassFailed,
    }
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    const CHOICES: [Surface; 2] = [Surface::Automatic, Surface::Solid];
    if let Some(n) = segment(id, SURFACE, CHOICES.len()) {
        act.change(|s| s.appearance.surface = CHOICES[n]);
    }
}
