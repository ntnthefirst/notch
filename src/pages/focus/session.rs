//! The focus view: the ring and the time on the left, with what a session
//! can be told to do under them, and in the middle what the session keeps
//! from the user, or how it went.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::format;
use super::super::layout::{Row, stack};
use super::super::text;
use super::parts::{self, caption, duration};
use super::{FOCUS, FocusEffect, nudge};
use crate::calendar::date::Span;
use crate::focus::{Phase, Session, Stat, StatValue, Summary};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::focus::{
    BUTTON_GAP, CHOICES_WIDTH, GROUP_GAP, MARK, MARK_GAP, RING_GAP, RING_MARK, SESSION_CHOICES_MIN,
};
use crate::theme::kit::{CONTROL, SPACE_TIGHT};
use crate::theme::typography::{BODY, DISPLAY, HEADLINE};
use crate::ui::{Action, Button, Id, Label, Tone, Ui};

const SESSION: Id = FOCUS.child("session");
pub(super) const START: Id = SESSION.child("start");
pub(super) const LENGTHS: Id = SESSION.child("lengths");
pub(super) const PAUSE: Id = SESSION.child("pause");
pub(super) const EXTEND: Id = SESSION.child("extend");
pub(super) const STOP: Id = SESSION.child("stop");
pub(super) const DISMISS: Id = SESSION.child("dismiss");
const RING: Id = SESSION.child("ring");
pub(super) const TIME: Id = SESSION.child("time");
const UNDER: Id = SESSION.child("under");
const HEAD: Id = SESSION.child("head");
pub(super) const HELD: Id = SESSION.child("held");
const HELD_HINT: Id = SESSION.child("held-hint");
const LINE: Id = SESSION.child("line");

/// What the view is about right now.
#[derive(Clone, Copy)]
enum State<'a> {
    Idle,
    Running(&'a Session),
    Over(&'a Summary),
}

fn state<'a>(cx: &Context<'a>) -> State<'a> {
    let summary = cx
        .models
        .focus_board
        .and_then(|board| board.summary.as_ref());
    match (cx.models.focus, summary) {
        (Some(session), _) => State::Running(session),
        (None, Some(summary)) => State::Over(summary),
        (None, None) => State::Idle,
    }
}

/// How long the session of this choice is.
pub(in crate::pages) fn chosen_ms(length: usize) -> u64 {
    let minutes = SESSION_CHOICES_MIN.get(length).copied();
    minutes.unwrap_or(SESSION_CHOICES_MIN[0]) * MINUTE_MS
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    lead: Rect,
    middle: Rect,
    cx: &Context<'_>,
    length: usize,
) -> Result<()> {
    let (body, row) = lead.split_bottom(CONTROL, GROUP_GAP);
    // The buttons under the middle zone stand in line with these.
    let (_, under) = middle.split_bottom(CONTROL, GROUP_GAP);
    let nudge_row = Rect::new(middle.left(), row.top(), under.width(), row.height());
    match state(cx) {
        State::Idle => {
            let figure = format::remaining(chosen_ms(length));
            let under = Text::FocusReady.get(cx.lang);
            let face = Face {
                done: 0.0,
                mark: Icon::Focus,
                tone: Tone::Tertiary,
            };
            clock(ui, body, cx, face, &figure, under)?;
            start(ui, row, cx, length)?;
            what_it_does(ui, middle, cx)
        }
        State::Running(session) => {
            running(ui, body, row, cx, session)?;
            // A hint takes the place of the count while it shows.
            let board = cx.models.focus_board;
            match board.and_then(|board| board.nudge.as_ref().zip(Some(board))) {
                Some((hint, board)) => nudge::draw(ui, middle, nudge_row, cx, hint, board),
                None => held(ui, middle, cx, session),
            }
        }
        State::Over(summary) => {
            let under = if summary.completed {
                Text::FocusOver
            } else {
                Text::FocusStopped
            };
            let done = summary.focused_ms as f32 / summary.planned_ms.max(1) as f32;
            let figure = duration(cx.lang, summary.focused_ms);
            let face = Face {
                done,
                mark: Icon::Check,
                tone: Tone::Accent,
            };
            clock(ui, body, cx, face, &figure, under.get(cx.lang))?;
            let done = Button::new(Text::FocusDone.get(cx.lang)).primary();
            parts::buttons(ui, row, &[(DISMISS, done)])?;
            figures(ui, middle, cx, summary)
        }
    }
}

/// What the ring shows: how far along, and the mark inside it.
#[derive(Clone, Copy)]
struct Face {
    done: f32,
    mark: Icon,
    tone: Tone,
}

/// The ring, as high as the room it has, with the one large figure beside
/// it and a line under that.
fn clock(
    ui: &mut Ui<'_>,
    area: Rect,
    cx: &Context<'_>,
    face: Face,
    figure: &str,
    under: &str,
) -> Result<()> {
    let side = area.height();
    let (ring, words) = area.split_left(side, RING_GAP);
    let ring = ring.centered(Size::new(side, side));
    let name = Text::FocusProgress.get(cx.lang);
    ui.progress_ring(RING, ring, name, Some(face.done))?;
    let inside = ring.centered(Size::new(RING_MARK, RING_MARK));
    ui.icon(inside, face.mark, Style::Outline, face.tone)?;
    let styles = [DISPLAY, HEADLINE, BODY].map(|style| text::name(ui, style).tabular());
    let style = text::fitting(ui, figure, styles, words.width())?;
    let rows = [
        Row::new(text::line(ui, style), 0.0, 0),
        Row::new(text::line(ui, parts::style(ui)), 0.0, 1),
    ];
    let height = rows.iter().map(|row| row.height).sum::<f32>();
    let block = words.centered(Size::new(words.width(), height.min(words.height())));
    let [time, line] = stack(ui.snap_rect(block), rows);
    if let Some(rect) = time {
        ui.label(rect, Label::new(figure).style(style).id(TIME))?;
    }
    if let Some(rect) = line {
        caption(ui, rect, under, Tone::Secondary, UNDER)?;
    }
    Ok(())
}

/// The choice of a length and the button that starts.
fn start(ui: &mut Ui<'_>, row: Rect, cx: &Context<'_>, length: usize) -> Result<()> {
    let labels = SESSION_CHOICES_MIN.map(|minutes| minutes.to_string());
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let (choices, rest) = row.split_left(CHOICES_WIDTH, BUTTON_GAP);
    let name = Text::FocusLength.get(cx.lang);
    ui.segmented(LENGTHS, choices, name, &labels, length, false)?;
    let start = Button::new(Text::FocusStart.get(cx.lang)).primary();
    parts::buttons(ui, rest, &[(START, start)])
}

fn running(
    ui: &mut Ui<'_>,
    body: Rect,
    row: Rect,
    cx: &Context<'_>,
    session: &Session,
) -> Result<()> {
    let now = cx.now_ms();
    let left = session.remaining_ms(now);
    let paused = session.phase(now) == Phase::Paused;
    let under = if paused {
        Text::TilePaused.get(cx.lang).to_owned()
    } else {
        parts::wake_next_second(ui, cx, left);
        let seconds = i64::try_from(left.div_ceil(SECOND_MS)).unwrap_or(i64::MAX);
        let ends = cx.wall.local.plus(Span::seconds(seconds));
        let until = Text::TimeUntil.get(cx.lang);
        format!("{until} {}", format::clock(cx.regional, ends.time()))
    };
    let figure = format::remaining(left);
    let face = Face {
        done: session.progress(now),
        mark: if paused { Icon::Pause } else { Icon::Focus },
        tone: if paused {
            Tone::Secondary
        } else {
            Tone::Accent
        },
    };
    clock(ui, body, cx, face, &figure, &under)?;
    let label = if paused {
        Text::FocusResume
    } else {
        Text::FocusPause
    };
    let pause = Button::new(label.get(cx.lang)).primary();
    let extend = Button::new(Text::FocusExtend.get(cx.lang));
    let stop = Button::new(Text::FocusStop.get(cx.lang)).quiet();
    parts::buttons(ui, row, &[(PAUSE, pause), (EXTEND, extend), (STOP, stop)])
}

/// Before a session: the two things it will do.
fn what_it_does(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let line = text::line(ui, parts::style(ui)).max(MARK);
    let tall = text::line(ui, text::name(ui, BODY)).max(MARK);
    let rows = [
        Row::new(line, 0.0, 1),
        Row::new(tall, GROUP_GAP, 0),
        Row::new(tall, SPACE_TIGHT, 0),
    ];
    let [head, first, second] = stack(zone, rows);
    if let Some(rect) = head {
        let words = Text::FocusDuring.get(cx.lang);
        caption(ui, rect, words, Tone::Secondary, HEAD)?;
    }
    let lines = [
        (first, Icon::Bell, Text::FocusWaits),
        (second, Icon::Focus, Text::FocusDrift),
    ];
    for (index, (rect, icon, words)) in lines.into_iter().enumerate() {
        let Some(rect) = rect else { continue };
        let (mark, words_rect) = rect.split_left(MARK, MARK_GAP);
        let square = mark.centered(Size::new(MARK, MARK));
        ui.icon(square, icon, Style::Outline, Tone::Tertiary)?;
        let label = Label::new(words.get(cx.lang))
            .style(text::name(ui, BODY))
            .id(LINE.item(index as u64));
        ui.label(words_rect, label)?;
    }
    Ok(())
}

/// How many notifications wait, never what they say.
fn held(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>, session: &Session) -> Result<()> {
    let small = text::line(ui, parts::style(ui));
    let count = text::name(ui, HEADLINE).tabular();
    let rows = [
        Row::new(small, 0.0, 1),
        Row::new(text::line(ui, count), SPACE_TIGHT, 0),
        Row::new(small, 0.0, 2),
    ];
    let [head, number, hint] = stack(zone, rows);
    if let Some(rect) = head {
        let words = Text::FocusHeld.get(cx.lang);
        caption(ui, rect, words, Tone::Secondary, HEAD)?;
    }
    if let Some(rect) = number {
        let total = session.held().total().to_string();
        ui.label(rect, Label::new(&total).style(count).id(HELD))?;
    }
    if let Some(rect) = hint {
        let words = Text::FocusHeldLater.get(cx.lang);
        caption(ui, rect, words, Tone::Tertiary, HELD_HINT)?;
    }
    Ok(())
}

/// The summary of a session: a label and a number per line.
fn figures(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>, summary: &Summary) -> Result<()> {
    let small = text::line(ui, parts::style(ui));
    let line = text::line(ui, text::name(ui, BODY));
    // The first of the figures is the large one on the left.
    let [_, pauses, held, nudges] = summary.stats();
    let rows = [
        Row::new(small, 0.0, 1),
        Row::new(line, GROUP_GAP, 0),
        Row::new(line, SPACE_TIGHT, 0),
        Row::new(line, SPACE_TIGHT, 2),
    ];
    let [head, rest @ ..] = stack(zone, rows);
    if let Some(rect) = head {
        let words = Text::FocusSummary.get(cx.lang);
        caption(ui, rect, words, Tone::Secondary, HEAD)?;
    }
    for (index, (rect, stat)) in rest.into_iter().zip([held, pauses, nudges]).enumerate() {
        if let Some(rect) = rect {
            figure(ui, rect, cx, stat, LINE.item(index as u64))?;
        }
    }
    Ok(())
}

fn figure(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>, stat: Stat, id: Id) -> Result<()> {
    let value = match stat.value {
        StatValue::Count(count) => count.to_string(),
        StatValue::Duration(ms) => duration(cx.lang, ms),
    };
    let style = text::name(ui, BODY).tabular();
    let width = text::width(ui, &value, style)?.min(rect.width() / 2.0);
    let (words, number) = rect.split_right(width, BUTTON_GAP);
    let label = Label::new(stat.label.get(cx.lang))
        .style(text::name(ui, BODY))
        .tone(Tone::Secondary)
        .id(id);
    ui.label(words, label)?;
    ui.label(
        number,
        Label::new(&value)
            .style(style)
            .trailing()
            .id(id.child("value")),
    )?;
    Ok(())
}

/// A control of this view was used. Returns whether `action` was for it.
pub(super) fn act(
    action: Action,
    cx: &Context<'_>,
    reply: &mut Reply<'_>,
    length: &mut usize,
) -> bool {
    let Action::Activate(id) = action else {
        return false;
    };
    if nudge::act(id, cx, reply) {
        return true;
    }
    for index in 0..SESSION_CHOICES_MIN.len() {
        if id == LENGTHS.item(index as u64) {
            *length = index;
            return true;
        }
    }
    // What the session is now decides, not what it was at the last frame.
    let now = cx.now_ms();
    let wish = match (id, state(cx)) {
        (START, State::Idle) => FocusEffect::Start(chosen_ms(*length)),
        (PAUSE, State::Running(session)) if session.phase(now) == Phase::Paused => {
            FocusEffect::Resume
        }
        (PAUSE, State::Running(_)) => FocusEffect::Pause,
        (EXTEND, State::Running(_)) => FocusEffect::Extend,
        (STOP, State::Running(_)) => FocusEffect::Stop,
        (DISMISS, State::Over(_)) => FocusEffect::Dismiss,
        _ => return [START, PAUSE, EXTEND, STOP, DISMISS].contains(&id),
    };
    reply.ask(Effect::Focus(wish));
    true
}
