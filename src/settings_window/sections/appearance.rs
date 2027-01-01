//! How the panel looks.

use super::super::block::{Below, Block, Control, Line};
use super::{Act, Cx, segment};
use crate::look::Obstacle;
use crate::settings::appearance::{Bubble, Colours, Surface};
use crate::strings::Text;
use crate::ui::{Id, Tone};

const COLOURS: Id = Id::new("settings.colours");
const SURFACE: Id = Id::new("settings.surface");
const BUBBLE: Id = Id::new("settings.bubble");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let colours = Control::Choice {
        id: COLOURS,
        labels: [Text::PrefsAutomatic, Text::PrefsLight, Text::PrefsDark]
            .map(|text| cx.say(text))
            .to_vec(),
        chosen: cx.model.settings.appearance.colours as usize,
    };
    let surface = Control::Choice {
        id: SURFACE,
        labels: [Text::PrefsAutomatic, Text::PrefsSolid]
            .map(|text| cx.say(text))
            .to_vec(),
        // Glass does what automatic does, so a choice of it reads as that.
        chosen: usize::from(cx.model.settings.appearance.surface == Surface::Solid),
    };
    let mut blocks = vec![
        Line::new(COLOURS, cx.say(Text::PrefsColours))
            .note(cx.say(Text::PrefsColoursNote))
            .control(colours)
            .into(),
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
    let bubble = bubble(cx);
    if let Some(why) = cx.model.glass {
        blocks.push(Block::Text {
            key: SURFACE.child("why"),
            text: cx.say(reason(why)),
            tone: Tone::Secondary,
        });
    }
    blocks.push(bubble);
    blocks
}

/// What the bubble behind the page icons is filled with.
fn bubble(cx: &Cx<'_>) -> Block {
    let chosen = cx.model.settings.appearance.bubble;
    let names = Bubble::ALL.iter().map(|bubble| cx.say(name(*bubble)));
    Line::new(BUBBLE, cx.say(Text::PrefsBubble))
        .note(cx.say(Text::PrefsBubbleNote))
        .below(Below::Bubbles {
            id: BUBBLE,
            chosen: Bubble::ALL
                .iter()
                .position(|bubble| *bubble == chosen)
                .unwrap_or(0),
            names: names.collect(),
        })
        .into()
}

const fn name(bubble: Bubble) -> Text {
    match bubble {
        Bubble::White => Text::PrefsWhite,
        Bubble::Blue => Text::PrefsBlue,
        Bubble::Green => Text::PrefsGreen,
        Bubble::Orange => Text::PrefsOrange,
        Bubble::Purple => Text::PrefsPurple,
        Bubble::Pink => Text::PrefsPink,
        Bubble::Glass => Text::PrefsGlass,
    }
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
    if let Some(n) = segment(id, COLOURS, Colours::ALL.len()) {
        act.change(|s| s.appearance.colours = Colours::ALL[n]);
    }
    const CHOICES: [Surface; 2] = [Surface::Automatic, Surface::Solid];
    if let Some(n) = segment(id, SURFACE, CHOICES.len()) {
        act.change(|s| s.appearance.surface = CHOICES[n]);
    }
    for (n, bubble) in Bubble::ALL.iter().enumerate() {
        if id == BUBBLE.item(n as u64) {
            act.change(|s| s.appearance.bubble = *bubble);
        }
    }
}
