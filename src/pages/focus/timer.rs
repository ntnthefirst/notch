//! The timer beside the focus session: three lengths to start it with,
//! the time that is left, and when it ran out.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::format;
use super::super::layout::{Row, stack};
use super::super::text;
use super::parts::{self, caption};
use super::{FOCUS, FocusEffect};
use crate::calendar::date::Span;
use crate::focus::{Countdown, Phase};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::focus::{GROUP_GAP, TIMER_CHOICES_MIN};
use crate::theme::kit::{CHIP, CONTROL, SPACE_TIGHT};
use crate::theme::typography::HEADLINE;
use crate::ui::{Action, Button, Id, Label, Role, Tone, Ui};

const TIMER: Id = FOCUS.child("timer");
pub(super) const CHOICE: Id = TIMER.child("choice");
pub(super) const PAUSE: Id = TIMER.child("pause");
pub(super) const STOP: Id = TIMER.child("stop");
const HEAD: Id = TIMER.child("head");
pub(super) const TIME: Id = TIMER.child("time");
const UNDER: Id = TIMER.child("under");

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    // The group says what the bare numbers of the chips are about.
    let name = Text::TileTimer.get(cx.lang);
    ui.group(TIMER, Role::Group, zone, name, |ui| contents(ui, zone, cx))
}

fn contents(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let (body, row) = zone.split_bottom(CONTROL, GROUP_GAP);
    let small = text::line(ui, parts::style(ui));
    let large = text::name(ui, HEADLINE).tabular();
    let rows = [
        Row::new(small, 0.0, 2),
        Row::new(text::line(ui, large), SPACE_TIGHT, 0),
        Row::new(small, 0.0, 1),
    ];
    let [head, figure, under] = stack(body, rows);
    if let Some(rect) = head {
        let words = Text::TileTimer.get(cx.lang);
        caption(ui, rect, words, Tone::Secondary, HEAD)?;
    }
    let Some(timer) = cx.models.timer else {
        if let Some(rect) = figure {
            let words = Text::TimerPick.get(cx.lang);
            caption(ui, rect, words, Tone::Tertiary, UNDER)?;
        }
        return choices(ui, row);
    };
    let now = cx.now_ms();
    let phase = timer.phase(now);
    if let Some(rect) = figure {
        let words = match phase {
            Phase::Done => Text::TimerOver.get(cx.lang).to_owned(),
            _ => format::remaining(timer.remaining_ms(now)),
        };
        ui.label(rect, Label::new(&words).style(large).id(TIME))?;
    }
    if let Some(rect) = under {
        line_under(ui, rect, cx, timer, phase)?;
    }
    buttons(ui, row, cx, phase)
}

/// When it ends, or that it stands still.
fn line_under(
    ui: &mut Ui<'_>,
    rect: Rect,
    cx: &Context<'_>,
    timer: &Countdown,
    phase: Phase,
) -> Result<()> {
    let words = match phase {
        Phase::Done => return Ok(()),
        Phase::Paused => Text::TilePaused.get(cx.lang).to_owned(),
        Phase::Running => {
            let left = timer.remaining_ms(cx.now_ms());
            parts::wake_next_second(ui, cx, left);
            let seconds = i64::try_from(left.div_ceil(SECOND_MS)).unwrap_or(i64::MAX);
            let ends = cx.wall.local.plus(Span::seconds(seconds));
            let until = Text::TimeUntil.get(cx.lang);
            format!("{until} {}", format::clock(cx.regional, ends.time()))
        }
    };
    caption(ui, rect, &words, Tone::Secondary, UNDER)
}

/// The lengths a timer starts with, each a chip.
fn choices(ui: &mut Ui<'_>, row: Rect) -> Result<()> {
    // The unit stands in the line above: there is no room for it thrice.
    let labels = TIMER_CHOICES_MIN.map(|minutes| minutes.to_string());
    let mut widths = [0.0; TIMER_CHOICES_MIN.len()];
    for (width, label) in widths.iter_mut().zip(&labels) {
        *width = ui.chip_width(label)?;
    }
    let gaps = SPACE_TIGHT * (widths.len() - 1) as f32;
    let share = ((row.width() - gaps) / widths.iter().sum::<f32>()).min(1.0);
    let mut left = row.left();
    for (index, (label, width)) in labels.iter().zip(widths).enumerate() {
        let width = (width * share).floor();
        let place = Rect::new(left, row.top(), width, row.height());
        let chip = place.centered(Size::new(width, CHIP));
        ui.chip(CHOICE.item(index as u64), chip, label, false, false)?;
        left += width + SPACE_TIGHT;
    }
    Ok(())
}

fn buttons(ui: &mut Ui<'_>, row: Rect, cx: &Context<'_>, phase: Phase) -> Result<()> {
    let stop = Button::new(Text::FocusStop.get(cx.lang)).quiet();
    let label = match phase {
        Phase::Running => Text::FocusPause,
        Phase::Paused => Text::FocusResume,
        Phase::Done => {
            let done = Button::new(Text::FocusDone.get(cx.lang));
            return parts::buttons(ui, row, &[(STOP, done)]);
        }
    };
    let pause = Button::new(label.get(cx.lang));
    parts::buttons(ui, row, &[(PAUSE, pause), (STOP, stop)])
}

pub(super) fn act(action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
    let Action::Activate(id) = action else {
        return;
    };
    let phase = cx.models.timer.map(|timer| timer.phase(cx.now_ms()));
    let chosen = TIMER_CHOICES_MIN
        .iter()
        .enumerate()
        .find(|(index, _)| id == CHOICE.item(*index as u64));
    let wish = match (chosen, phase) {
        (Some((_, minutes)), None) => FocusEffect::StartTimer(minutes * MINUTE_MS),
        (None, Some(Phase::Running)) if id == PAUSE => FocusEffect::PauseTimer,
        (None, Some(Phase::Paused)) if id == PAUSE => FocusEffect::ResumeTimer,
        (None, Some(_)) if id == STOP => FocusEffect::StopTimer,
        _ => return,
    };
    reply.ask(Effect::Focus(wish));
}
