//! The list: the questions that are open, then the sessions, those that
//! wait for the user first, then the notices.

use super::super::context::Context;
use super::super::text;
use super::{AI, AiEffect, AiView, words};
use crate::ai::hub::{NoticeView, QuestionView, SessionView, State};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::ai_page::{ENTRY, ENTRY_MARK, ENTRY_SPACE, VALUE_SHARE};
use crate::theme::clock::MINUTE_MS;
use crate::theme::kit::{ICON_BUTTON, SPACE, SPACE_TIGHT};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Id, Label, Row, Scroll, Status, Tone, Ui};

pub(super) const LIST: Id = AI.child("list");
const QUESTION: Id = LIST.child("question");
const SESSION: Id = LIST.child("session");
const NOTICE: Id = LIST.child("notice");
const CLOSE: Id = LIST.child("close-notice");
const EMPTY: Id = AI.child("empty");
const SAID: Id = AI.child("said");

/// The most lines the sentence about a link runs to.
const SAID_LINES: u32 = 3;

pub(super) fn question_row(question: u64) -> Id {
    QUESTION.item(question)
}

pub(super) fn notice_close(notice: u64) -> Id {
    CLOSE.item(notice)
}

enum Entry<'a> {
    Question(&'a QuestionView),
    Session(&'a SessionView),
    Notice(&'a NoticeView),
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    mut area: Rect,
    cx: &Context<'_>,
    model: &AiView,
    scroll: &mut Scroll,
) -> Result<()> {
    if let Some(said) = model.said {
        area = sentence(ui, area, said.get(cx.lang))?;
    }
    let entries: Vec<Entry<'_>> = model
        .open(cx.now_ms())
        .map(Entry::Question)
        .chain(model.sessions.iter().map(Entry::Session))
        .chain(model.notices.iter().map(Entry::Notice))
        .collect();
    if entries.is_empty() {
        return empty(ui, area, cx, model);
    }
    let two = text::line(ui, BODY) + text::line(ui, text::frame(ui, CAPTION));
    let height = ENTRY.max((two + 2.0 * SPACE_TIGHT).ceil());
    let step = height + ENTRY_SPACE;
    let count = entries.len();
    let length = count as f32 * step - ENTRY_SPACE;
    let name = Text::AiSessions.get(cx.lang);
    ui.scroll_area(LIST, area, name, scroll, length, |ui, content| {
        for (index, entry) in entries.iter().enumerate() {
            let top = content.top() + index as f32 * step;
            let rect = Rect::new(content.left(), top, content.width(), height);
            row(ui, rect, cx, model, entry, (index, count))?;
        }
        Ok(())
    })
}

/// The sentence about the last change of a link, along the bottom.
fn sentence(ui: &mut Ui<'_>, area: Rect, said: &str) -> Result<Rect> {
    let style = text::frame(ui, CAPTION);
    let lines = text::lines(ui, said, style, area.width(), SAID_LINES)?;
    let height = lines as f32 * text::line(ui, style);
    let (rest, line) = area.split_bottom(height, SPACE);
    let label = Label::new(said).style(style).tone(Tone::Secondary);
    ui.label(line, label.lines(lines).id(SAID))?;
    Ok(rest)
}

fn empty(ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>, model: &AiView) -> Result<()> {
    let linked = model
        .tools
        .iter()
        .any(|link| matches!(link.state, Some(super::LinkState::On { .. })));
    let hint = if linked {
        Text::AiNothingYet
    } else {
        Text::AiNoSessionsHint
    };
    let status = Status::empty(Text::AiNoSessions.get(cx.lang), hint.get(cx.lang))
        .icon(Icon::Ai, Tone::Tertiary);
    ui.status(EMPTY, area, status)
}

/// What one row says, and the mark before it.
struct Words<'a> {
    title: &'a str,
    under: String,
    value: String,
    detail: &'a str,
    mark: (Icon, Tone),
}

fn said_of<'a>(entry: &Entry<'a>, cx: &Context<'_>, model: &AiView) -> Words<'a> {
    let lang = cx.lang;
    let gone = cx.now_ms().saturating_sub(model.at_ms);
    match *entry {
        Entry::Question(question) => {
            let name = words::tool_name(question.tool, lang);
            let asks = format!("{name} {}", Text::AiAsks.get(lang));
            Words {
                title: &question.text,
                under: words::joined(&[&asks, &question.project]),
                value: super::super::format::remaining(model.remaining_ms(question, cx.now_ms())),
                detail: &question.text,
                mark: (Icon::Waiting, Tone::Warning),
            }
        }
        Entry::Session(session) => {
            let name = words::tool_name(session.tool, lang);
            let title = match session.project.as_str() {
                "" => name,
                project => project,
            };
            let lasted = words::lasted(lang, session.elapsed_ms.saturating_add(gone));
            Words {
                title,
                under: words::joined(&[name, &session.message]),
                value: words::joined(&[state_word(session.state, lang), &lasted]),
                detail: &session.message,
                mark: state_mark(session.state),
            }
        }
        Entry::Notice(notice) => Words {
            title: &notice.title,
            under: words::joined(&[&notice.project, &notice.body]),
            value: words::lasted(lang, notice.age_ms.saturating_add(gone)),
            detail: &notice.body,
            mark: (Icon::Info, Tone::Secondary),
        },
    }
}

fn state_word(state: State, lang: Lang) -> &'static str {
    let word = match state {
        State::Working => Text::AiWorking,
        State::Waiting => Text::AiWaiting,
        State::Done => Text::AiDone,
    };
    word.get(lang)
}

fn state_mark(state: State) -> (Icon, Tone) {
    match state {
        State::Working => (Icon::Working, Tone::Accent),
        State::Waiting => (Icon::Waiting, Tone::Warning),
        State::Done => (Icon::Success, Tone::Positive),
    }
}

fn row(
    ui: &mut Ui<'_>,
    rect: Rect,
    cx: &Context<'_>,
    model: &AiView,
    entry: &Entry<'_>,
    (index, count): (usize, usize),
) -> Result<()> {
    let mut said = said_of(entry, cx, model);
    // A value that would crowd out the title goes in front of the line
    // below it, as happens with large text.
    let figure = text::frame(ui, BODY).tabular();
    if text::width(ui, &said.value, figure)? > rect.width() * VALUE_SHARE {
        said.under = words::joined(&[&said.value, &said.under]);
        said.value.clear();
    }
    let id = match entry {
        Entry::Question(question) => question_row(question.id),
        Entry::Session(session) => SESSION.item(session.id),
        Entry::Notice(notice) => NOTICE.item(notice.id),
    };
    let mut look = Row::new(said.title)
        .subtitle(&said.under)
        .value(&said.value)
        .detail(said.detail)
        .leading(ENTRY_MARK)
        .position(index, count);
    if let Entry::Notice(_) = entry {
        look = look.trailing(ICON_BUTTON);
    }
    // The close button lies on the row, so the row is drawn first.
    let slots = ui.row(id, rect, look)?;
    let square = slots.leading.centered(Size::new(ENTRY_MARK, ENTRY_MARK));
    ui.icon(square, said.mark.0, Style::Outline, said.mark.1)?;
    if let Entry::Notice(notice) = entry {
        let button = slots.trailing.centered(Size::new(ICON_BUTTON, ICON_BUTTON));
        let close = Button::new(Text::AiCloseNotice.get(cx.lang)).faint();
        ui.icon_button(notice_close(notice.id), button, close, Icon::Close)?;
    }
    // Times are said to the minute.
    if !matches!(entry, Entry::Question(_)) {
        ui.wake_at(cx.next_tick(MINUTE_MS));
    } else {
        ui.wake_at(cx.next_tick(crate::theme::clock::SECOND_MS));
    }
    Ok(())
}

/// The question a press on `id` opens.
pub(super) fn opens(id: Id, cx: &Context<'_>, model: &AiView) -> Option<u64> {
    let mut open = model.open(cx.now_ms());
    open.find(|question| question_row(question.id) == id)
        .map(|question| question.id)
}

/// What a press on `id` asks for, when it closes a notice.
pub(super) fn closes(id: Id, model: &AiView) -> Option<AiEffect> {
    model
        .notices
        .iter()
        .find(|notice| notice_close(notice.id) == id)
        .map(|notice| AiEffect::DismissNotice(notice.id))
}
