//! The focus session or the timer on the home page: a ring that closes,
//! the time that is left, and the two things to do about it. While
//! nothing runs there is one button that starts a session.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::focus::{FocusEffect, chosen_ms, wake_next_second};
use super::super::format;
use super::super::smart::{self, Showing};
use super::card::widget_id;
use super::dial::{self, Dial};
use crate::calendar::date::Span;
use crate::focus::Phase;
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::render::Result;
use crate::settings::home::Widget;
use crate::strings::Text;
use crate::theme::clock::SECOND_MS;
use crate::theme::home::{PLAY, SKIP, TRANSPORT_SPACE};
use crate::theme::kit::CONTROL;
use crate::ui::{Button, Id, Symbol, Tone, Ui};

const FOCUS: Id = widget_id(Widget::Focus);
pub(super) const START: Id = FOCUS.child("start");
pub(super) const PAUSE: Id = FOCUS.child("pause");
pub(super) const STOP: Id = FOCUS.child("stop");

/// What is counted down, whichever of the two it is.
struct Running {
    title: Text,
    left_ms: u64,
    done: f32,
    paused: bool,
    is_timer: bool,
}

fn running(cx: &Context<'_>) -> Option<Running> {
    let now = cx.now_ms();
    match smart::counting(cx)? {
        Showing::Focus(session) => Some(Running {
            title: Text::PageFocus,
            left_ms: session.remaining_ms(now),
            done: session.progress(now),
            paused: session.phase(now) == Phase::Paused,
            is_timer: false,
        }),
        Showing::Timer(timer) => Some(Running {
            title: Text::TileTimer,
            left_ms: timer.remaining_ms(now),
            done: timer.progress(now),
            paused: timer.phase(now) == Phase::Paused,
            is_timer: true,
        }),
        _ => None,
    }
}

/// How long the session is that starts here: as chosen on its own page.
pub(super) fn length_ms(cx: &Context<'_>) -> u64 {
    chosen_ms(cx.models.focus_board.map_or(0, |board| board.length))
}

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let lang = cx.lang;
    let Some(running) = running(cx) else {
        return idle(ui, zone, cx);
    };
    let line = if running.paused {
        Text::TilePaused.get(lang).to_owned()
    } else {
        wake_next_second(ui, cx, running.left_ms);
        let seconds = i64::try_from(running.left_ms.div_ceil(SECOND_MS)).unwrap_or(i64::MAX);
        let ends = cx.wall.local.plus(Span::seconds(seconds));
        let until = Text::TimeUntil.get(lang);
        format!("{until} {}", format::clock(cx.regional, ends.time()))
    };
    let tone = if running.paused {
        Tone::Secondary
    } else {
        Tone::Accent
    };
    let icon = if running.is_timer {
        Icon::Timer
    } else {
        Icon::Focus
    };
    let dial = Dial {
        widget: Widget::Focus,
        name: Text::FocusProgress.get(lang),
        done: running.done,
        tone,
        mark: (icon, tone),
        figure: &format::remaining(running.left_ms),
        title: running.title.get(lang),
        line: &line,
    };
    let row = dial::draw(ui, zone, &dial)?;
    controls(ui, row, cx, running.paused)
}

/// Pause or go on, and stop, in the middle of the row as the controls of
/// the music are.
fn controls(ui: &mut Ui<'_>, row: Rect, cx: &Context<'_>, paused: bool) -> Result<()> {
    let both = row.centered(Size::new(PLAY + TRANSPORT_SPACE + SKIP, PLAY));
    let (pause, stop) = both.split_left(PLAY, TRANSPORT_SPACE);
    let name = if paused {
        Text::FocusResume
    } else {
        Text::FocusPause
    };
    let button = Button::new(name.get(cx.lang)).second_form(!paused);
    ui.icon_button(PAUSE, ui.snap_rect(pause), button, Symbol::PlayPause)?;
    let stop = stop.centered(Size::new(SKIP, SKIP));
    let button = Button::new(Text::FocusStop.get(cx.lang));
    ui.icon_button(STOP, ui.snap_rect(stop), button, Symbol::Solid(Icon::Stop))
}

fn idle(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let figure = format::remaining(length_ms(cx));
    let dial = Dial {
        widget: Widget::Focus,
        name: Text::FocusProgress.get(cx.lang),
        done: 0.0,
        tone: Tone::Secondary,
        mark: (Icon::Focus, Tone::Tertiary),
        figure: &figure,
        title: Text::PageFocus.get(cx.lang),
        line: "",
    };
    let row = dial::draw(ui, zone, &dial)?;
    let label = Text::FocusStart.get(cx.lang);
    let width = ui.button_width(label)?.min(row.width());
    let place = row.centered(Size::new(width, CONTROL));
    ui.button(START, ui.snap_rect(place), Button::new(label))
}

/// A control of this widget was used. Returns whether `id` is one of them.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let effect = if id == START {
        // Started from somewhere else since the frame, it goes on.
        running(cx)
            .is_none()
            .then(|| FocusEffect::Start(length_ms(cx)))
    } else if id == PAUSE {
        running(cx).map(|running| match (running.is_timer, running.paused) {
            (false, false) => FocusEffect::Pause,
            (false, true) => FocusEffect::Resume,
            (true, false) => FocusEffect::PauseTimer,
            (true, true) => FocusEffect::ResumeTimer,
        })
    } else if id == STOP {
        running(cx).map(|running| {
            if running.is_timer {
                FocusEffect::StopTimer
            } else {
                FocusEffect::Stop
            }
        })
    } else {
        return false;
    };
    reply.asks(effect.map(Effect::Focus));
    true
}
