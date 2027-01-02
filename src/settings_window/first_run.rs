//! The first run: how to open the notch, whether it starts with Windows
//! and which pages show. Each screen can be skipped, and nothing is
//! switched on without a click.

use super::block::{Block, Line};
use super::column;
use super::effect::SettingsEffect;
use super::first_run_art;
use super::model::Model;
use super::sections::{Act, Cx};
use super::state::State;
use crate::geometry::Rect;
use crate::pages::{page, text};
use crate::render::Result;
use crate::settings::pages::Page;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, SPACE, SPACE_WIDE};
use crate::theme::settings_window::{FIRST_COLUMN, FIRST_PAD, NOTE_LINES, TITLE_LINES};
use crate::theme::title_bar::HEIGHT;
use crate::theme::typography::{BODY, CAPTION, HEADLINE};
use crate::ui::{Button, Id, Label, Tone, Ui};

/// How many screens there are.
pub const STEPS: u8 = 3;

const SKIP: Id = Id::new("first.skip");
const NEXT: Id = Id::new("first.next");
const START: Id = Id::new("first.start");
const SHOW: Id = Id::new("first.page");
const CONTENT: Id = Id::new("first.content");
const TITLE: Id = Id::new("first.title");
const NOTE: Id = Id::new("first.note");
const STEP: Id = Id::new("first.step");

fn blocks(step: u8, cx: &Cx<'_>) -> (Text, Text, Vec<Block>) {
    let shortcut = cx.model.settings.shortcuts.toggle;
    match step {
        0 => {
            // The note must not send somebody to a shortcut there is not.
            let (note, value) = match shortcut {
                Some(shortcut) => (Text::FirstOpenNote, shortcut.to_string()),
                None => (Text::FirstOpenNoteNoKeys, cx.say(Text::PrefsShortcutNone)),
            };
            let line = Line::new(STEP.child("shortcut"), cx.say(Text::PrefsShortcutToggle))
                .control(super::block::Control::Value(value));
            (Text::FirstOpenTitle, note, vec![line.into()])
        }
        1 => {
            let line = Line::new(START, cx.say(Text::PrefsStartWithWindows)).switch(
                START,
                cx.model.starts_with_windows,
                false,
            );
            (
                Text::FirstStartTitle,
                Text::FirstStartNote,
                vec![line.into()],
            )
        }
        _ => {
            let pages = &cx.model.settings.pages;
            let lines = pages.order.pages().iter().map(|&one| {
                let id = SHOW.child(one.code());
                Line::new(id, cx.say(page::title(one)))
                    .switch(id, pages.is_enabled(one), false)
                    .into()
            });
            (Text::FirstPagesTitle, Text::FirstPagesNote, lines.collect())
        }
    }
}

/// Draws the screen of `state` and returns where its content lies.
pub(super) fn draw(ui: &mut Ui<'_>, whole: Rect, model: &Model, state: &mut State) -> Result<Rect> {
    let lang = model.lang();
    let step = state.first_run.unwrap_or(0).min(STEPS - 1);
    let (title, note, blocks) = blocks(step, &Cx { model, state, lang });
    let width = (whole.width() - 2.0 * FIRST_PAD).min(FIRST_COLUMN);
    let left = whole.left() + (whole.width() - width) / 2.0;
    let mut top = HEIGHT + FIRST_PAD / 2.0;
    for (words, style, most, id, tone) in [
        (title, HEADLINE, TITLE_LINES, TITLE, Tone::Primary),
        (note, BODY, NOTE_LINES, NOTE, Tone::Secondary),
    ] {
        let words = words.get(lang);
        let high = text::lines(ui, words, style, width, most)? as f32 * text::line(ui, style);
        let label = Label::new(words).style(style).tone(tone).lines(most).id(id);
        ui.label(Rect::new(left, top, width, high), label)?;
        top += high + SPACE;
    }
    if let Some(notice) = &state.notice {
        let high =
            text::lines(ui, notice, CAPTION, width, NOTE_LINES)? as f32 * text::line(ui, CAPTION);
        let label = Label::new(notice)
            .style(CAPTION)
            .tone(Tone::Warning)
            .lines(NOTE_LINES)
            .id(NOTE.child("notice"));
        ui.label(Rect::new(left, top, width, high), label)?;
        top += high + SPACE;
    }
    let foot = whole.bottom() - FIRST_PAD / 2.0 - CONTROL;
    let view = Rect::new(
        whole.left(),
        top + SPACE,
        whole.width(),
        foot - top - SPACE - SPACE_WIDE,
    );
    let length = column::height(ui, &blocks, width)? + SPACE;
    let fields = &state.fields;
    let name = title.get(lang);
    ui.scroll_area(
        CONTENT,
        view,
        name,
        &mut state.scroll,
        length,
        |ui, content| {
            let area = Rect::new(left, content.top(), width, content.height());
            column::draw(ui, &blocks, area, fields)?;
            if step == 0 {
                let under = content.top() + length;
                let room = Rect::new(left, under, width, view.bottom() - under - SPACE);
                first_run_art::draw(ui, room)?;
            }
            Ok(())
        },
    )?;
    footer(ui, Rect::new(left, foot, width, CONTROL), step, lang)?;
    Ok(Rect::new(left, view.top(), width, view.height()))
}

fn footer(ui: &mut Ui<'_>, row: Rect, step: u8, lang: crate::strings::Lang) -> Result<()> {
    let last = step + 1 == STEPS;
    let next = if last {
        Text::FirstDone
    } else {
        Text::FirstNext
    }
    .get(lang);
    let next_width = ui.button_width(next)?;
    let counter = format!("{} {}/{STEPS}", Text::FirstStep.get(lang), step + 1);
    let mut left = row.left();
    if !last {
        let skip = Text::FirstSkip.get(lang);
        let wide = ui.button_width(skip)?;
        ui.button(
            SKIP,
            Rect::new(left, row.top(), wide, row.height()),
            Button::new(skip).quiet(),
        )?;
        left += wide + SPACE_WIDE;
    }
    let right = row.right() - next_width;
    let counted = Rect::new(left, row.top(), right - left - SPACE_WIDE, row.height());
    let label = Label::new(&counter)
        .style(CAPTION)
        .tone(Tone::Tertiary)
        .trailing()
        .id(STEP);
    ui.label(counted, label)?;
    ui.button(
        NEXT,
        Rect::new(right, row.top(), next_width, row.height()),
        Button::new(next).primary(),
    )
}

/// Leaves the first run for good and closes the window.
fn done(act: &mut Act<'_>) {
    act.state.first_run = None;
    act.change(|s| s.general.first_run_done = true);
    act.out.push(SettingsEffect::Close);
}

fn advance(act: &mut Act<'_>) {
    let step = act.state.first_run.unwrap_or(0) + 1;
    if step >= STEPS {
        done(act);
    } else {
        act.state.first_run = Some(step);
        act.state.scroll = Default::default();
    }
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    if id == NEXT {
        advance(act);
    } else if id == SKIP {
        // Skipping leaves this screen as it is and goes to the next one.
        advance(act);
    } else if id == START {
        act.out.push(SettingsEffect::StartWithWindows(
            !act.model.starts_with_windows,
        ));
    } else if let Some(&one) = Page::ALL.iter().find(|one| SHOW.child(one.code()) == id) {
        let on = !act.model.settings.pages.is_enabled(one);
        act.change(|s| s.pages.set_enabled(one, on));
    }
}
