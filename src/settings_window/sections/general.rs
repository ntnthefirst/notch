//! Language, Windows, how the notch shows and the shortcuts.

use super::super::block::{Block, Control, Line, Press};
use super::super::effect::SettingsEffect;
use super::{Act, Cx, segment};
use crate::hotkeys::Action;
use crate::settings::general::{Language, Mode};
use crate::settings::pages::Page;
use crate::settings::shortcut::Shortcut;
use crate::strings::Text;
use crate::ui::{Emphasis, Id};

const LANGUAGE: Id = Id::new("settings.language");
const START: Id = Id::new("settings.start");
const EXPLORER: Id = Id::new("settings.explorer");
const MODE: Id = Id::new("settings.mode");
const DOWNLOADS: Id = Id::new("settings.downloads");
const RECORD: Id = Id::new("settings.shortcut.record");
const RESET: Id = Id::new("settings.shortcut.reset");
const NONE: Id = Id::new("settings.shortcut.none");

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let general = &cx.model.settings.general;
    let language = Control::Choice {
        id: LANGUAGE,
        labels: [
            Text::PrefsLanguageSystem,
            Text::PrefsDutch,
            Text::PrefsEnglish,
        ]
        .map(|text| cx.say(text))
        .to_vec(),
        chosen: index(Language::ALL, general.language),
    };
    let mode = Control::Choice {
        id: MODE,
        labels: [Text::PrefsAutoHide, Text::PrefsAlways]
            .map(|text| cx.say(text))
            .to_vec(),
        chosen: index(Mode::ALL, general.mode),
    };
    let mut blocks = vec![
        Line::new(LANGUAGE, cx.say(Text::PrefsLanguage))
            .note(cx.say(Text::PrefsLanguageNote))
            .control(language)
            .into(),
        cx.head(Text::PrefsWindows),
        Line::new(START, cx.say(Text::PrefsStartWithWindows))
            .note(cx.say(Text::PrefsStartWithWindowsNote))
            .switch(START, cx.model.starts_with_windows, false)
            .into(),
        Line::new(EXPLORER, cx.say(Text::SettingExplorerMenu))
            .note(format!(
                "{} {}",
                cx.say(Text::PrefsExplorerNote),
                cx.say(Text::SettingExplorerMenuHint)
            ))
            .switch(EXPLORER, cx.model.in_explorer_menu, false)
            .into(),
        cx.head(Text::PrefsShowing),
        Line::new(MODE, cx.say(Text::PrefsMode))
            .note(cx.say(Text::PrefsModeNote))
            .control(mode)
            .into(),
        Line::new(DOWNLOADS, cx.say(Text::PrefsDownloads))
            .note(cx.say(Text::PrefsDownloadsNote))
            .switch(DOWNLOADS, general.offer_downloads, false)
            .into(),
        cx.head(Text::PrefsShortcuts),
    ];
    for (n, action) in Action::ALL.into_iter().enumerate() {
        blocks.push(shortcut(cx, n, action).into());
    }
    blocks
}

fn shortcut(cx: &Cx<'_>, n: usize, action: Action) -> Line {
    let shortcuts = &cx.model.settings.shortcuts;
    let current = action.shortcut(shortcuts);
    let title = match action {
        Action::Toggle => Text::PrefsShortcutToggle,
        Action::OpenClipboard => Text::PrefsShortcutClipboard,
    };
    let recording = cx.state.recording == Some(action);
    let label = match current {
        _ if recording => cx.say(Text::PrefsRecording),
        Some(shortcut) => shortcut.to_string(),
        None => cx.say(Text::PrefsShortcutChoose),
    };
    let line = Line::new(RECORD.item(n as u64), cx.say(title)).buttons(vec![
        Press::new(RECORD.item(n as u64), label)
            .emphasis(if recording {
                Emphasis::Primary
            } else {
                Emphasis::Plain
            })
            .toggled(recording),
        Press::new(NONE.item(n as u64), cx.say(Text::PrefsShortcutNone))
            .emphasis(Emphasis::Quiet)
            .toggled(current.is_none()),
        Press::new(RESET.item(n as u64), cx.say(Text::PrefsReset))
            .emphasis(Emphasis::Quiet)
            .disabled(current == Some(default_of(action))),
    ]);
    if recording {
        let refused = cx.state.refused.clone();
        match refused {
            Some(why) => line.warn(why),
            None => line.note(cx.say(Text::PrefsRecordingNote)),
        }
    } else {
        let off =
            action == Action::OpenClipboard && !cx.model.settings.pages.is_enabled(Page::Clipboard);
        match &cx.model.shortcut_problems[n] {
            Some(why) => line.warn(why.clone()),
            None if off => line.note(cx.say(Text::PrefsShortcutPageOff)),
            None => line,
        }
    }
}

fn default_of(action: Action) -> Shortcut {
    match action {
        Action::Toggle => Shortcut::TOGGLE,
        Action::OpenClipboard => Shortcut::CLIPBOARD,
    }
}

pub(super) fn index<T: PartialEq + Copy>(all: &[T], one: T) -> usize {
    all.iter().position(|&other| other == one).unwrap_or(0)
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    if let Some(n) = segment(id, LANGUAGE, Language::ALL.len()) {
        act.change(|s| s.general.language = Language::ALL[n]);
    } else if let Some(n) = segment(id, MODE, Mode::ALL.len()) {
        act.change(|s| s.general.mode = Mode::ALL[n]);
    } else if id == DOWNLOADS {
        act.change(|s| s.general.offer_downloads = !s.general.offer_downloads);
    } else if id == START {
        act.out.push(SettingsEffect::StartWithWindows(
            !act.model.starts_with_windows,
        ));
    } else if id == EXPLORER {
        act.out
            .push(SettingsEffect::ExplorerMenu(!act.model.in_explorer_menu));
    } else {
        for (n, action) in Action::ALL.into_iter().enumerate() {
            if id == RECORD.item(n as u64) {
                let again = act.state.recording == Some(action);
                act.state.record((!again).then_some(action));
            } else if id == RESET.item(n as u64) {
                act.state.record(None);
                let default = Some(default_of(action));
                act.out.push(SettingsEffect::Shortcut(action, default));
            } else if id == NONE.item(n as u64) {
                act.state.record(None);
                act.out.push(SettingsEffect::Shortcut(action, None));
            }
        }
    }
}
