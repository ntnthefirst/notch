//! How long a session lasts, what waits for its end and which apps
//! distract.

use super::super::block::{Below, Block, Control, Line, Press};
use super::super::fields::APP;
use super::general::index;
use super::{Act, Cx, segment};
use crate::edit::Editor;
use crate::edit::Mode;
use crate::notifications::Access;
use crate::settings::focus::{Apps, Length};
use crate::settings::pages::Page;
use crate::strings::Text;
use crate::ui::{Emphasis, Id, Tone};

const LENGTH: Id = Id::new("settings.focus.length");
const HOLD: Id = Id::new("settings.focus.hold");
const ADD: Id = Id::new("settings.focus.add");
const ROW: Id = Id::new("settings.focus.app");
const REMOVE: Id = Id::new("settings.focus.remove");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let focus = &cx.model.settings.focus;
    let length = Control::Choice {
        id: LENGTH,
        labels: Length::ALL
            .iter()
            .map(|one| format!("{} {}", one.minutes(), cx.say(Text::PrefsMinutes)))
            .collect(),
        chosen: index(Length::ALL, focus.length),
    };
    let add = Press::new(ADD, cx.say(Text::PrefsAdd))
        .disabled(cx.state.fields.app.text().trim().is_empty());
    let mut blocks = vec![
        Line::new(LENGTH, cx.say(Text::PrefsSessionLength))
            .control(length)
            .into(),
        holding(cx).into(),
        cx.head(Text::PrefsDistracting),
        Line::new(ADD, cx.say(Text::PrefsAppName))
            .note(cx.say(Text::PrefsDistractingNote))
            .below(Below::Field {
                id: APP,
                name: cx.say(Text::PrefsAppName),
                placeholder: cx.say(Text::PrefsAppName),
            })
            .buttons(vec![add])
            .into(),
    ];
    if focus.distracting.names().is_empty() {
        blocks.push(Block::Text {
            key: ROW.child("none"),
            text: cx.say(Text::PrefsNoApps),
            tone: Tone::Secondary,
        });
    }
    for (n, name) in focus.distracting.names().iter().enumerate() {
        let remove = format!("{}: {name}", cx.say(Text::PrefsRemove));
        let button = Press::new(REMOVE.item(n as u64), remove)
            .icon(crate::icons::Icon::Close)
            .emphasis(Emphasis::Quiet);
        blocks.push(
            Line::new(ROW.item(n as u64), name.clone())
                .buttons(vec![button])
                .into(),
        );
    }
    blocks
}

/// The switch cannot be turned while there is nothing it could hold, and
/// says why.
fn holding(cx: &Cx<'_>) -> Line {
    let model = cx.model;
    let why = if !model.settings.pages.is_enabled(Page::Notifications) {
        Some(Text::PrefsHoldPageOff)
    } else if model
        .notification_access
        .is_some_and(|access| access != Access::Allowed)
    {
        Some(Text::PrefsHoldNoAccess)
    } else {
        None
    };
    let note = match why {
        Some(why) => format!("{} {}", cx.say(why), cx.say(Text::PrefsOnlyInNotch)),
        None => format!(
            "{} {}",
            cx.say(Text::PrefsHoldNote),
            cx.say(Text::PrefsOnlyInNotch)
        ),
    };
    let on = model.settings.focus.hold_notifications;
    Line::new(HOLD, cx.say(Text::PrefsHold))
        .note(note)
        .switch(HOLD, on, why.is_some())
}

fn add(act: &mut Act<'_>) {
    let typed = act.state.fields.app.text().trim().to_owned();
    let names = act.model.settings.focus.distracting.names();
    let next = Apps::new(names.iter().map(String::as_str).chain([typed.as_str()]));
    act.state.fields.app = Editor::new(Mode::SingleLine);
    act.change(|s| s.focus.distracting = next);
}

pub(super) fn entered(field: Id, act: &mut Act<'_>) {
    if field == APP {
        add(act);
    }
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    let focus = &act.model.settings.focus;
    let names = focus.distracting.names();
    if let Some(n) = segment(id, LENGTH, Length::ALL.len()) {
        act.change(|s| s.focus.length = Length::ALL[n]);
    } else if id == HOLD {
        let hold = !focus.hold_notifications;
        act.change(|s| s.focus.hold_notifications = hold);
    } else if id == ADD {
        add(act);
    } else if let Some(n) = (0..names.len()).find(|&n| REMOVE.item(n as u64) == id) {
        let kept = names.iter().enumerate().filter(|(at, _)| *at != n);
        let next = Apps::new(kept.map(|(_, name)| name));
        act.change(|s| s.focus.distracting = next);
    }
}
