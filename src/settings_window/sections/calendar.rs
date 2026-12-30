//! Subscribed calendars: add by link, rename, recolour, remove. A link is
//! a secret: once added only its host shows.

use super::super::block::{Below, Block, Lead, Line, Press};
use super::super::effect::SettingsEffect;
use super::super::fields::{self, LINK, NAME, RENAME};
use super::super::model::CalendarEntry;
use super::super::state::Pending;
use super::{Act, Cx};
use crate::platform::protect::SecretLink;
use crate::strings::Text;
use crate::theme::calendar::COLOURS;
use crate::ui::{Emphasis, Id, Tone};

const ADD: Id = Id::new("settings.calendar.add");
const NEW_COLOUR: Id = Id::new("settings.calendar.new-colour");
const COLOUR: Id = Id::new("settings.calendar.colour");
const ROW: Id = Id::new("settings.calendar.row");
const EDIT: Id = Id::new("settings.calendar.edit");
const SAVE: Id = Id::new("settings.calendar.save");
const REMOVE: Id = Id::new("settings.calendar.remove");
const SURE: Id = Id::new("settings.calendar.sure");
const CANCEL: Id = Id::new("settings.calendar.cancel");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let mut blocks = vec![cx.head(Text::PrefsCalendarAdd), add(cx).into()];
    blocks.push(cx.head(Text::PrefsYourCalendars));
    if cx.model.calendars.is_empty() {
        blocks.push(Block::Text {
            key: ROW.child("none"),
            text: cx.say(Text::PrefsNoCalendars),
            tone: Tone::Secondary,
        });
    }
    for entry in &cx.model.calendars {
        blocks.push(row(cx, entry).into());
    }
    blocks
}

fn field(id: Id, name: String, placeholder: String) -> Below {
    Below::Field {
        id,
        name,
        placeholder,
    }
}

fn add(cx: &Cx<'_>) -> Line {
    let empty = cx.state.fields.link.text().trim().is_empty();
    let line = Line::new(ADD, cx.say(Text::PrefsLink))
        .note(cx.say(Text::PrefsCalendarAddNote))
        .below(field(LINK, cx.say(Text::PrefsLink), "https://".to_owned()))
        .below(field(
            NAME,
            cx.say(Text::PrefsName),
            cx.say(Text::PrefsNameHint),
        ))
        .below(Below::Swatches {
            id: NEW_COLOUR,
            chosen: cx.state.colour,
            name: cx.say(Text::PrefsColour),
        });
    let button = Press::new(ADD, cx.say(Text::PrefsAdd))
        .emphasis(Emphasis::Primary)
        .disabled(empty);
    let line = line.buttons(vec![button]);
    if cx.state.bad_link {
        line.warn(cx.say(Text::PrefsBadLink))
    } else {
        line
    }
}

fn title(cx: &Cx<'_>, entry: &CalendarEntry) -> String {
    if entry.name.is_empty() {
        cx.say(Text::PrefsUnnamed)
    } else {
        entry.name.clone()
    }
}

fn row(cx: &Cx<'_>, entry: &CalendarEntry) -> Line {
    let n = u64::from(entry.id);
    let colour = COLOURS[usize::from(entry.colour) % COLOURS.len()];
    let mut line = Line::new(ROW.item(n), title(cx, entry)).lead(Lead::Dot(colour));
    line = if entry.stale {
        line.warn(format!(
            "{}. {}",
            entry.host,
            cx.say(Text::PrefsUnreachable)
        ))
    } else {
        line.note(entry.host.clone())
    };
    let quiet = |id: Id, text| Press::new(id.item(n), cx.say(text)).emphasis(Emphasis::Quiet);
    if cx.state.pending == Some(Pending::RemoveCalendar(entry.id)) {
        return line.buttons(vec![
            Press::new(SURE.item(n), cx.say(Text::PrefsYesRemove)).emphasis(Emphasis::Danger),
            quiet(CANCEL, Text::PrefsCancel),
        ]);
    }
    match cx.state.editing {
        Some((id, chosen)) if id == entry.id => line
            .below(field(
                RENAME,
                cx.say(Text::PrefsName),
                cx.say(Text::PrefsNameHint),
            ))
            .below(Below::Swatches {
                id: COLOUR,
                chosen,
                name: cx.say(Text::PrefsColour),
            })
            .buttons(vec![
                Press::new(SAVE.item(n), cx.say(Text::PrefsSave)).emphasis(Emphasis::Primary),
                quiet(CANCEL, Text::PrefsCancel),
            ]),
        _ => line.buttons(vec![
            quiet(EDIT, Text::PrefsEdit),
            quiet(REMOVE, Text::PrefsRemove),
        ]),
    }
}

fn subscribe(act: &mut Act<'_>) {
    let text = act.state.fields.link.text().trim().to_owned();
    if text.is_empty() {
        return;
    }
    let Some(link) = SecretLink::new(&text) else {
        act.state.bad_link = true;
        return;
    };
    act.out.push(SettingsEffect::AddCalendar {
        name: act.state.fields.name.text().trim().to_owned(),
        colour: act.state.colour,
        link,
    });
}

fn save(act: &mut Act<'_>) {
    if let Some((id, colour)) = act.state.editing.take() {
        let name = act.state.fields.rename.text().trim().to_owned();
        act.out
            .push(SettingsEffect::ChangeCalendar { id, name, colour });
    }
}

pub(super) fn entered(field: Id, act: &mut Act<'_>) {
    match field {
        LINK | NAME => subscribe(act),
        RENAME => save(act),
        _ => {}
    }
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    for n in 0..COLOURS.len() {
        if id == NEW_COLOUR.item(n as u64) {
            act.state.colour = n as u8;
        }
        if id == COLOUR.item(n as u64)
            && let Some((_, colour)) = &mut act.state.editing
        {
            *colour = n as u8;
        }
    }
    if id == ADD {
        subscribe(act);
    }
    for entry in &act.model.calendars {
        let n = u64::from(entry.id);
        if id == EDIT.item(n) {
            act.state.pending = None;
            act.state.editing = Some((entry.id, entry.colour));
            act.state.fields.rename = fields::filled(&entry.name);
        } else if id == SAVE.item(n) {
            save(act);
        } else if id == REMOVE.item(n) {
            act.state.editing = None;
            act.state.pending = Some(Pending::RemoveCalendar(entry.id));
        } else if id == SURE.item(n) {
            act.state.pending = None;
            act.out.push(SettingsEffect::RemoveCalendar(entry.id));
        } else if id == CANCEL.item(n) {
            act.state.pending = None;
            act.state.editing = None;
        }
    }
}
