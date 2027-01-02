//! Version and newer versions, licence, and what is from others.

use super::super::block::{Below, Block, Control, Line, Press};
use super::super::effect::SettingsEffect;
use super::{Act, Cx};
use crate::app::updates::{Looked, Stage, UpdateAct};
use crate::pages::format;
use crate::pages::regional::Regional;
use crate::strings::{Lang, Text};
use crate::ui::{Emphasis, Id};
use crate::updates::record::Newer;
use crate::updates::{OWN, Trouble, source};

const ABOUT: Id = Id::new("settings.about");
const UPDATES: Id = ABOUT.child("updates");
const TROUBLE: Id = ABOUT.child("trouble");
const AUTOMATIC: Id = ABOUT.child("automatic");
const LOOK: Id = ABOUT.child("look");
const INSTALL: Id = ABOUT.child("install");
const PAGE: Id = ABOUT.child("page");
const PROGRESS: Id = ABOUT.child("progress");

/// The copyright line of the licence that ships with the code.
fn copyright() -> &'static str {
    let mut lines = include_str!("../../../LICENSE").lines();
    lines
        .find(|line| line.starts_with("Copyright"))
        .unwrap_or_default()
}

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let mut blocks = vec![
        Line::new(ABOUT.child("version"), cx.say(Text::PrefsVersion))
            .control(Control::Value(OWN.to_string()))
            .into(),
    ];
    blocks.extend(updates(cx).into_iter().map(Block::from));
    blocks.extend([
        Line::new(AUTOMATIC, cx.say(Text::UpdateAutomatic))
            .note(cx.say(Text::UpdateAutomaticNote))
            .switch(AUTOMATIC, cx.model.settings.updates.automatic, false)
            .into(),
        Line::new(ABOUT.child("licence"), cx.say(Text::PrefsLicence))
            .note(format!("MIT. {}", copyright()))
            .into(),
        cx.head(Text::PrefsThirdParty),
        Line::new(ABOUT.child("weather"), "Open-Meteo")
            .note(cx.say(Text::PrefsThirdWeather))
            .into(),
        Line::new(ABOUT.child("icons"), "Simple Icons")
            .note(cx.say(Text::PrefsThirdIcons))
            .into(),
        Line::new(ABOUT.child("rust"), "windows-rs")
            .note(cx.say(Text::PrefsThirdRust))
            .into(),
    ]);
    blocks
}

fn with(text: String, what: &str) -> String {
    text.replace("{}", what)
}

/// How it stands with newer versions: one row, and another one for what
/// went wrong with the version that the first is about.
fn updates(cx: &Cx<'_>) -> Vec<Line> {
    let view = &cx.model.updates;
    if let Some(newer) = &view.newer {
        let mut lines = vec![version(cx, newer)];
        lines.extend(view.trouble.map(|trouble| went_wrong(cx, TROUBLE, trouble)));
        return lines;
    }
    let line = Line::new(UPDATES, cx.say(Text::UpdateTitle));
    let line = match (view.stage, view.trouble, view.looked) {
        (Stage::Idle, Some(trouble), _) => went_wrong(cx, UPDATES, trouble),
        (Stage::Idle, None, Some(looked)) => line.note(with(
            cx.say(Text::UpdateCurrent),
            &when(cx.lang, cx.model.regional, looked),
        )),
        (Stage::Idle, None, None) => line.note(cx.say(Text::UpdateNever)),
        _ => line.note(cx.say(Text::UpdateLooking)),
    };
    vec![add(line, look(cx))]
}

/// The version that is newer than this one, with what is new in it and how
/// far it is.
fn version(cx: &Cx<'_>, newer: &Newer) -> Line {
    let title = with(cx.say(Text::UpdateNewer), &newer.version.to_string());
    let line = Line::new(UPDATES, title);
    let percent = match cx.model.updates.stage {
        Stage::Fetching(percent) => percent,
        Stage::Restarting => return line.note(cx.say(Text::UpdateRestarting)),
        Stage::Idle | Stage::Looking => {
            let notes = match (newer.installable, newer.notes.is_empty()) {
                (false, _) => cx.say(Text::UpdateByHand),
                (true, true) => cx.say(Text::UpdateNoNotes),
                (true, false) => newer.notes.clone(),
            };
            let first = if newer.installable {
                Press::new(INSTALL, cx.say(Text::UpdateInstall))
            } else {
                Press::new(PAGE, cx.say(Text::UpdatePage))
            };
            let first = first
                .emphasis(Emphasis::Primary)
                .disabled(cx.model.updates.stage != Stage::Idle);
            return line
                .note(notes)
                .buttons(vec![first, look(cx).emphasis(Emphasis::Quiet)]);
        }
    };
    let words = with(cx.say(Text::UpdateFetching), &percent.to_string());
    line.note(words.clone()).below(Below::Progress {
        id: PROGRESS,
        name: words,
        part: f32::from(percent) / 100.0,
    })
}

fn went_wrong(cx: &Cx<'_>, key: Id, trouble: Trouble) -> Line {
    let mut words = cx.say(trouble.text());
    if let Trouble::FellBack(version) = trouble {
        words = with(words, &version.to_string());
    }
    let line = Line::new(key, cx.say(Text::UpdateTitle)).warn(words);
    // A version that Notch cannot put in place has the button already.
    let has_page = cx
        .model
        .updates
        .newer
        .as_ref()
        .is_some_and(|newer| !newer.installable);
    if trouble.offers_page() && !has_page {
        add(line, Press::new(PAGE, cx.say(Text::UpdatePage)))
    } else {
        line
    }
}

/// `line` with one more button.
fn add(line: Line, press: Press) -> Line {
    use super::super::block::Widget;
    let mut widgets = match &line.control {
        Control::Widgets(widgets) => widgets.clone(),
        _ => Vec::new(),
    };
    widgets.push(Widget::Press(press));
    line.control(Control::Widgets(widgets))
}

fn look(cx: &Cx<'_>) -> Press {
    let busy = cx.model.updates.stage != Stage::Idle;
    Press::new(LOOK, cx.say(Text::UpdateLook)).disabled(busy)
}

/// When that was, as in "vandaag 14:05".
fn when(lang: Lang, regional: Regional, looked: Looked) -> String {
    let time = format::clock(regional, looked.at.time());
    let day = if looked.today {
        Text::UpdateToday.get(lang).to_owned()
    } else {
        format::day_month(lang, regional, looked.at.date())
    };
    format!("{day} {time}")
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    if id == AUTOMATIC {
        act.change(|settings| settings.updates.automatic ^= true);
    } else if id == LOOK {
        act.out.push(SettingsEffect::Update(UpdateAct::Look));
    } else if id == INSTALL {
        act.out.push(SettingsEffect::Update(UpdateAct::Install));
    } else if id == PAGE {
        act.out.push(SettingsEffect::OpenSite(source::PAGE));
    }
}
