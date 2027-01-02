//! What Notch keeps and where, and how to make it forget.

use super::super::block::{Block, Line, Press};
use super::super::effect::SettingsEffect;
use super::super::state::Pending;
use super::{Act, Cx};
use crate::pages::page;
use crate::settings::pages::Page;
use crate::smart::counters::{AppUsage, Used};
use crate::strings::Text;
use crate::ui::{Emphasis, Id, Tone};

const KEPT: Id = Id::new("settings.privacy.kept");
const FOLDER: Id = Id::new("settings.privacy.folder");
const COPY: Id = Id::new("settings.privacy.copy");
const CLIPBOARD: Id = Id::new("settings.privacy.clipboard");
const KEEP: Id = Id::new("settings.privacy.keep");
const HABITS: Id = Id::new("settings.privacy.habits");
const APP: Id = Id::new("settings.privacy.app");
const SURE: Id = Id::new("settings.privacy.sure");
const CANCEL: Id = Id::new("settings.privacy.cancel");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    // In three, so each stays readable at the largest text.
    let kept = [
        (
            KEPT,
            Text::PrefsKeptHere,
            &[
                Text::PrefsKeptSettings,
                Text::PrefsKeptNotes,
                Text::PrefsKeptWidgets,
                Text::PrefsKeptShelf,
                Text::PrefsKeptAi,
                Text::PrefsKeptUpdates,
                Text::PrefsKeptKey,
            ][..],
        ),
        (
            KEPT.child("calendar"),
            Text::PageCalendar,
            &[
                Text::PrefsKeptEvents,
                Text::PrefsKeptLinks,
                Text::PrefsKeptCopies,
                Text::PrefsKeptUnsent,
            ][..],
        ),
        (
            KEPT.child("accounts"),
            Text::AccountsTitle,
            &[Text::PrefsKeptAccounts, Text::PrefsKeptMail][..],
        ),
    ];
    let mut blocks = vec![
        cx.head(Text::PrefsKept),
        Line::new(FOLDER, cx.say(Text::PrefsDataFolder))
            .note(cx.model.data_folder.clone())
            .buttons(vec![Press::new(COPY, cx.say(Text::PrefsCopy))])
            .into(),
    ];
    for (id, title, items) in kept {
        // One to a line: some of them have a comma of their own.
        let list: Vec<String> = items.iter().map(|text| cx.say(*text)).collect();
        let line = Line::new(id, cx.say(title)).note(list.join("\n"));
        blocks.push(line.into());
    }
    blocks.extend([
        Line::new(KEPT.child("memory"), cx.say(Text::PrefsKeptMemory))
            .note(cx.say(Text::PrefsKeptClipboard))
            .into(),
        cx.head(Text::PageClipboard),
        keeping(cx).into(),
        cx.head(Text::PrefsClear),
        clearing(
            cx,
            CLIPBOARD,
            Pending::ClearClipboard,
            (Text::PrefsClearClipboard, Text::PrefsClearClipboardNote),
            false,
        )
        .into(),
        cx.head(Text::PrefsCounters),
        clearing(
            cx,
            HABITS,
            Pending::ResetHabits,
            (Text::PrefsCountersRow, Text::PrefsCountersNote),
            cx.model.habits.is_empty() && !cx.model.waved_away,
        )
        .into(),
    ]);
    if cx.model.habits.is_empty() {
        blocks.push(Block::Text {
            key: APP.child("none"),
            text: cx.say(Text::CountersEmpty),
            tone: Tone::Tertiary,
        });
    }
    for (n, usage) in cx.model.habits.iter().enumerate() {
        blocks.push(habit(cx, n, usage).into());
    }
    blocks
}

/// The switch that is the pause button of the clipboard page as well.
fn keeping(cx: &Cx<'_>) -> Line {
    let settings = &cx.model.settings;
    let page_on = settings.pages.is_enabled(Page::Clipboard);
    let note = if page_on {
        Text::PrefsClipboardKeepNote
    } else {
        Text::PrefsClipboardPageOff
    };
    Line::new(KEEP, cx.say(Text::PrefsClipboardKeep))
        .note(cx.say(note))
        .switch(KEEP, page_on && settings.clipboard.keep, !page_on)
}

/// A row with a button that asks "are you sure" before it does anything.
fn clearing(
    cx: &Cx<'_>,
    id: Id,
    what: Pending,
    (title, note): (Text, Text),
    nothing: bool,
) -> Line {
    let line = Line::new(id, cx.say(title)).note(cx.say(note));
    // What the user pinned goes as well, and is named before it does.
    let pinned = cx.model.pinned;
    let sure = if what == Pending::ClearClipboard && pinned > 0 {
        let also = cx.say(Text::PrefsSurePinned);
        format!("{} {also} {pinned}.", cx.say(Text::PrefsSure))
    } else {
        cx.say(Text::PrefsSure)
    };
    if cx.state.pending != Some(what) {
        let button = Press::new(id, cx.say(Text::PrefsClear)).disabled(nothing);
        return line.buttons(vec![button]);
    }
    line.note(sure).buttons(vec![
        Press::new(SURE, cx.say(Text::PrefsYesClear)).emphasis(Emphasis::Danger),
        Press::new(CANCEL, cx.say(Text::PrefsCancel)).emphasis(Emphasis::Quiet),
    ])
}

fn habit(cx: &Cx<'_>, n: usize, usage: &AppUsage) -> Line {
    let said =
        |name: String, used: &Used| format!("{name}, {} {}", used.uses, cx.say(Text::PrefsUses));
    let pages = usage.pages.iter().map(|used| {
        let page = Page::ALL.iter().find(|page| page.code() == used.name);
        let name = page.map_or_else(|| used.name.clone(), |&page| cx.say(page::title(page)));
        said(name, used)
    });
    let formats = usage.formats.iter();
    let formats = formats.map(|used| said(used.name.to_uppercase(), used));
    let each: Vec<String> = pages.chain(formats).collect();
    Line::new(APP.item(n as u64), usage.app.clone()).note(each.join("\n"))
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    if id == COPY {
        let folder = act.model.data_folder.clone();
        act.out.push(SettingsEffect::Copy(folder.into()));
    } else if id == KEEP {
        act.change(|s| s.clipboard.keep = !s.clipboard.keep);
    } else if id == CLIPBOARD {
        act.state.pending = Some(Pending::ClearClipboard);
    } else if id == HABITS {
        act.state.pending = Some(Pending::ResetHabits);
    } else if id == CANCEL {
        act.state.pending = None;
    } else if id == SURE {
        match act.state.pending.take() {
            Some(Pending::ClearClipboard) => act.out.push(SettingsEffect::ClearClipboard),
            Some(Pending::ResetHabits) => act.out.push(SettingsEffect::ResetHabits),
            _ => {}
        }
    }
}
