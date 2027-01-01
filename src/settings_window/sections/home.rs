//! What the home page shows: by itself, or chosen for each place.

use super::super::block::{Below, Block, Control, Line, Press};
use super::{Act, Cx, segment};
use crate::pages::home::{widget_icon, widget_name};
use crate::settings::home::{Layout, PLACES, Widget};
use crate::strings::Text;
use crate::ui::{Id, Tone};

const LAYOUT: Id = Id::new("settings.home.layout");
const PLACE: Id = Id::new("settings.home.place");

/// What the places are called, from left to right.
const NAMES: [Text; PLACES] = [
    Text::PrefsHomeLeft,
    Text::PrefsHomeMiddle,
    Text::PrefsHomeRight,
];

/// The choice of `widget` for the place `at`.
const fn choice(at: usize, widget: usize) -> Id {
    PLACE.item(at as u64).item(widget as u64)
}

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let home = &cx.model.settings.home;
    let layout = Control::Choice {
        id: LAYOUT,
        labels: [Text::PrefsAutomatic, Text::PrefsHomeFixed]
            .map(|text| cx.say(text))
            .to_vec(),
        chosen: usize::from(home.layout == Layout::Fixed),
    };
    let line = Line::new(LAYOUT, cx.say(Text::PrefsHomeLayout))
        .note(cx.say(Text::PrefsHomeLayoutNote))
        .control(layout);
    if home.layout == Layout::Automatic {
        return vec![line.into()];
    }
    let places = home.places();
    let mut blocks = vec![
        line.below(Below::Zones {
            id: LAYOUT.child("drawing"),
            places,
            names: places.map(|widget| cx.say(widget_name(widget))),
        })
        .into(),
        cx.head(Text::PrefsHomePlaces),
    ];
    for (at, (place, chosen)) in NAMES.into_iter().zip(places).enumerate() {
        blocks.push(row(cx, at, place, chosen).into());
    }
    blocks.push(Block::Text {
        key: PLACE.child("swap"),
        text: cx.say(Text::PrefsHomeSwap),
        tone: Tone::Tertiary,
    });
    blocks
}

/// One place, with every widget it can have.
fn row(cx: &Cx<'_>, at: usize, place: Text, chosen: Widget) -> Line {
    let choices = Widget::ALL.iter().enumerate().map(|(n, widget)| {
        Press::new(choice(at, n), cx.say(widget_name(*widget)))
            .icon(widget_icon(*widget))
            .toggled(*widget == chosen)
    });
    Line::new(PLACE.item(at as u64), cx.say(place))
        .note(cx.say(widget_name(chosen)))
        .buttons(choices.collect())
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    if let Some(n) = segment(id, LAYOUT, Layout::ALL.len()) {
        act.change(|s| s.home.layout = Layout::ALL[n]);
        return;
    }
    for at in 0..PLACES {
        let widgets = Widget::ALL.iter().enumerate();
        for (_, widget) in widgets.filter(|(n, _)| choice(at, *n) == id) {
            act.change(|s| s.home.put(at, *widget));
        }
    }
}
