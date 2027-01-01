//! A question: who asks and what on the left, the answers on the right.
//! Every answer is the same button, in the order the tool gave them.

use super::super::context::Context;
use super::super::format;
use super::super::layout::hairline_between;
use super::super::text;
use super::{AI, AiEffect, AiPage, AiView, Drawn, words};
use crate::ai::hub::QuestionView;
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::ai_page::{ANSWER_SPACE, ASK_GAP, ASK_HEAD, ASK_WIDTH};
use crate::theme::clock::SECOND_MS;
use crate::theme::kit::{ICON_BUTTON, ROW_TALL, SPACE, SPACE_TIGHT};
use crate::theme::pages::ZONE_GAP;
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Id, Label, Scroll, Tone, Ui, icon_inset};

pub const BACK: Id = AI.child("back");
pub(super) const DISMISS: Id = AI.child("dismiss");
const WHO: Id = AI.child("who");
const TIME: Id = AI.child("time-left");
pub(super) const TEXT: Id = AI.child("question");
const WORDS: Id = AI.child("question-words");
pub(super) const ANSWERS: Id = AI.child("answers");
const ANSWER: Id = AI.child("answer");

/// The most lines the text of a question can run to in its zone.
const TEXT_LINES: u32 = 40;

/// The button of the answer at `index` of `question`. A button belongs to
/// one question only, so a press meant for one never reaches another.
pub fn answer_id(question: u64, index: usize) -> Id {
    ANSWER.item(question).item(index as u64)
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    area: Rect,
    cx: &Context<'_>,
    model: &AiView,
    page: &mut AiPage,
    (id, armed): (u64, bool),
) -> Result<()> {
    let Some(question) = model.question(id, cx.now_ms()) else {
        return Ok(());
    };
    page.drawn = Some(Drawn {
        id,
        text: question.text.clone(),
        options: question.options.clone(),
    });
    let (ask, answers) = area.split_left(ASK_WIDTH, 2.0 * ZONE_GAP);
    hairline_between(ui, ask, answers);
    let (head, body) = ask.split_top(ASK_HEAD, ASK_GAP);
    header(ui, head, cx, model, question)?;
    text_of(ui, body, question, &mut page.text)?;
    buttons(ui, answers, cx, question, page, armed)
}

/// Back to the list, who asks, the time left and the way to say nothing.
fn header(
    ui: &mut Ui<'_>,
    head: Rect,
    cx: &Context<'_>,
    model: &AiView,
    question: &QuestionView,
) -> Result<()> {
    let button = Size::new(ICON_BUTTON, ICON_BUTTON);
    let (back, rest) = head.split_left(ICON_BUTTON, SPACE);
    let (rest, close) = rest.split_right(ICON_BUTTON, SPACE_TIGHT);
    let overview = Button::new(Text::AiOverview.get(cx.lang)).faint();
    // Its icon begins the line, above the words of the question.
    let back = back.centered(button).moved(-icon_inset(ICON_BUTTON), 0.0);
    ui.icon_button(BACK, back, overview, Icon::ChevronLeft)?;
    let remaining = model.remaining_ms(question, cx.now_ms());
    let left = format::remaining(remaining);
    let figure = text::frame(ui, CAPTION).tabular();
    let width = text::width(ui, &left, figure)?.min(rest.width() / 2.0);
    let (who, time) = rest.split_right(width, SPACE);
    let name = words::tool_name(question.tool, cx.lang);
    let asks = words::joined(&[name, &question.project]);
    let style = text::frame(ui, CAPTION).strong();
    ui.label(
        who,
        Label::new(&asks).style(style).tone(Tone::Warning).id(WHO),
    )?;
    let label = Label::new(&left).style(figure).tone(Tone::Secondary);
    ui.label(time, label.trailing().id(TIME))?;
    let dismiss = Button::new(Text::AiNoAnswer.get(cx.lang)).faint();
    ui.icon_button(DISMISS, close.centered(button), dismiss, Icon::Close)?;
    let wait = (remaining.saturating_sub(1)) % SECOND_MS + 1;
    ui.wake_at(cx.env.now + wait as f64 / SECOND_MS as f64);
    Ok(())
}

/// The full question, scrolling when it is longer than its zone.
fn text_of(
    ui: &mut Ui<'_>,
    body: Rect,
    question: &QuestionView,
    scroll: &mut Scroll,
) -> Result<()> {
    let words = question.text.as_str();
    let lines = text::lines(ui, words, BODY, body.width(), TEXT_LINES)?;
    let length = lines as f32 * text::line(ui, BODY);
    ui.scroll_area(TEXT, body, words, scroll, length, |ui, content| {
        let room = Rect::new(content.left(), content.top(), content.width(), length);
        ui.label(room, Label::new(words).lines(lines).id(WORDS))?;
        Ok(())
    })
}

/// Columns and height of the answers: one column when they all fit that
/// way, two when only that fits, else one that scrolls, so that large
/// text never breaks a word in a narrow button.
fn arrange(ui: &Ui<'_>, area: Rect, options: &[String]) -> Result<(usize, f32)> {
    let mut tallest = [0.0_f32; 2];
    for (columns, height) in (1..).zip(&mut tallest) {
        let width = column_width(area, columns);
        for option in options {
            *height = height.max(ui.choice_height(option, width)?);
        }
        let rows = options.len().div_ceil(columns) as f32;
        // Room to spare makes them larger, all alike.
        let most = (area.height() - (rows - 1.0) * ANSWER_SPACE) / rows;
        if *height <= most {
            return Ok((columns, most.min(height.max(ROW_TALL)).floor()));
        }
    }
    Ok((1, tallest[0]))
}

fn column_width(area: Rect, columns: usize) -> f32 {
    let gaps = (columns - 1) as f32 * ANSWER_SPACE;
    ((area.width() - gaps) / columns as f32).floor()
}

fn buttons(
    ui: &mut Ui<'_>,
    area: Rect,
    cx: &Context<'_>,
    question: &QuestionView,
    page: &mut AiPage,
    armed: bool,
) -> Result<()> {
    let options = &question.options;
    let (columns, height) = arrange(ui, area, options)?;
    let width = column_width(area, columns);
    let step = height + ANSWER_SPACE;
    let length = options.len().div_ceil(columns) as f32 * step - ANSWER_SPACE;
    let name = Text::AiAnswers.get(cx.lang);
    let (now, pace) = (cx.env.now, cx.env.pace);
    let scroll = &mut page.answers;
    let revealed = &mut page.revealed;
    ui.scroll_area(ANSWERS, area, name, scroll, length, |ui, content| {
        for (index, option) in options.iter().enumerate() {
            let left = content.left() + (index % columns) as f32 * (width + ANSWER_SPACE);
            let top = (index / columns) as f32 * step;
            let rect = Rect::new(left, content.top() + top, width, height);
            let id = answer_id(question.id, index);
            ui.choice(id, rect, option, (index, options.len()), !armed)?;
        }
        Ok(())
    })?;
    // An answer the keyboard moved to is brought into view, once.
    for index in 0..options.len() {
        let id = answer_id(question.id, index);
        if ui.levels(id, false).focus > 0.0 && *revealed != Some(id) {
            let top = (index / columns) as f32 * step;
            page.answers.reveal(top, top + height, now, pace);
            *revealed = Some(id);
            ui.animate();
        }
    }
    Ok(())
}

/// What a press on `id` asks for, while `question` shows.
pub(super) fn act(
    id: Id,
    question: u64,
    cx: &Context<'_>,
    model: &AiView,
    page: &mut AiPage,
    armed: bool,
) -> Option<AiEffect> {
    if id == BACK {
        page.shown = None;
        page.overview = true;
        return None;
    }
    let current = model.question(question, cx.now_ms())?;
    if id == DISMISS {
        return Some(AiEffect::DismissQuestion(question));
    }
    // Only what was on screen can be picked: a question that reads
    // differently by now is another question.
    let drawn = page.drawn.as_ref()?;
    let same =
        drawn.id == question && drawn.text == current.text && drawn.options == current.options;
    if !armed || !same {
        return None;
    }
    let option = (0..current.options.len()).find(|index| answer_id(question, *index) == id)?;
    Some(AiEffect::Answer { question, option })
}
