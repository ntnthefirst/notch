//! Subscribed calendars: add by link, rename, recolour, remove. A link is
//! a secret: once added only its host shows.

use super::super::block::{Below, Block, Lead, Line, Press};
use super::super::effect::SettingsEffect;
use super::super::fields::{self, LINK, NAME, RENAME};
use super::super::model::CalendarEntry;
use super::super::state::Pending;
use super::{Act, Cx, accounts};
use crate::platform::protect::SecretLink;
use crate::settings::pages::Page;
use crate::strings::Text;
use crate::theme::calendar::COLOURS;
use crate::ui::{Emphasis, Id, Tone};

const ADD: Id = Id::new("settings.calendar.add");
const REMINDERS: Id = Id::new("settings.calendar.reminders");
const NEW_COLOUR: Id = Id::new("settings.calendar.new-colour");
const COLOUR: Id = Id::new("settings.calendar.colour");
const ROW: Id = Id::new("settings.calendar.row");
const EDIT: Id = Id::new("settings.calendar.edit");
const SAVE: Id = Id::new("settings.calendar.save");
const REMOVE: Id = Id::new("settings.calendar.remove");
const SURE: Id = Id::new("settings.calendar.sure");
const CANCEL: Id = Id::new("settings.calendar.cancel");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let mut blocks = vec![reminders(cx).into()];
    blocks.extend(accounts::blocks(cx));
    blocks.extend([cx.head(Text::PrefsCalendarAdd), add(cx).into()]);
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

fn reminders(cx: &Cx<'_>) -> Line {
    let settings = &cx.model.settings;
    let page_on = settings.pages.is_enabled(Page::Calendar);
    let note = if page_on {
        Text::PrefsRemindersNote
    } else {
        Text::PrefsRemindersPageOff
    };
    Line::new(REMINDERS, cx.say(Text::PrefsReminders))
        .note(cx.say(note))
        .switch(REMINDERS, page_on && settings.calendar.reminders, !page_on)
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

pub(super) fn title(cx: &Cx<'_>, name: &str) -> String {
    if name.is_empty() {
        cx.say(Text::PrefsUnnamed)
    } else {
        name.to_owned()
    }
}

/// The button that starts to change a calendar.
pub(super) fn edit(cx: &Cx<'_>, id: u32) -> Press {
    let button = Press::new(EDIT.item(u64::from(id)), cx.say(Text::PrefsEdit));
    button.emphasis(Emphasis::Quiet)
}

/// The colour picked for a calendar that is being changed.
pub(super) fn chosen(cx: &Cx<'_>, id: u32) -> Option<u8> {
    let (editing, colour) = cx.state.editing?;
    (editing == id).then_some(colour)
}

/// The row of a calendar that is being changed.
pub(super) fn styling(cx: &Cx<'_>, line: Line, id: u32, colour: u8) -> Line {
    line.below(field(
        RENAME,
        cx.say(Text::PrefsName),
        cx.say(Text::PrefsNameHint),
    ))
    .below(Below::Swatches {
        id: COLOUR,
        chosen: colour,
        name: cx.say(Text::PrefsColour),
    })
    .buttons(vec![
        Press::new(SAVE.item(u64::from(id)), cx.say(Text::PrefsSave)).emphasis(Emphasis::Primary),
        Press::new(CANCEL, cx.say(Text::PrefsCancel)).emphasis(Emphasis::Quiet),
    ])
}

fn row(cx: &Cx<'_>, entry: &CalendarEntry) -> Line {
    let n = u64::from(entry.id);
    let mut line = Line::new(ROW.item(n), title(cx, &entry.name)).lead(Lead::Dot(entry.colour));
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
            Press::new(CANCEL, cx.say(Text::PrefsCancel)).emphasis(Emphasis::Quiet),
        ]);
    }
    match chosen(cx, entry.id) {
        Some(colour) => styling(cx, line, entry.id, colour),
        None => line.buttons(vec![edit(cx, entry.id), quiet(REMOVE, Text::PrefsRemove)]),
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
        _ => accounts::entered(field, act),
    }
}

/// Starts to change a calendar.
fn change(act: &mut Act<'_>, id: u32, name: &str, colour: u8) {
    act.state.pending = None;
    act.state.editing = Some((id, colour));
    act.state.fields.rename = fields::filled(name);
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    accounts::activate(id, act);
    if id == REMINDERS {
        act.change(|s| s.calendar.reminders = !s.calendar.reminders);
    }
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
    if id == CANCEL {
        act.state.pending = None;
        act.state.editing = None;
    }
    let linked = act.model.accounts.iter().flat_map(|entry| &entry.calendars);
    for one in linked {
        let Some(number) = one.calendar else {
            continue;
        };
        if id == EDIT.item(u64::from(number)) {
            change(act, number, &one.name, one.colour);
        } else if id == SAVE.item(u64::from(number)) {
            save(act);
        }
    }
    for entry in &act.model.calendars {
        let n = u64::from(entry.id);
        if id == EDIT.item(n) {
            change(act, entry.id, &entry.name, entry.colour);
        } else if id == SAVE.item(n) {
            save(act);
        } else if id == REMOVE.item(n) {
            act.state.editing = None;
            act.state.pending = Some(Pending::RemoveCalendar(entry.id));
        } else if id == SURE.item(n) {
            act.state.pending = None;
            act.out.push(SettingsEffect::RemoveCalendar(entry.id));
        }
    }
}
