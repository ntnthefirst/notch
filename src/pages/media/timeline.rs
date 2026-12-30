//! The timeline: where it is, how long it is, and going to another place
//! in it when the player allows that.
//!
//! While the user holds the timeline the player plays on undisturbed; it
//! is told once, when the timeline is let go. From then on the media model
//! shows the place that was asked for until the player confirms it, so
//! the timeline never jumps back.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::format;
use super::super::text;
use super::{MEDIA, MediaEffect, playing};
use crate::geometry::Rect;
use crate::media::{Control, Session, SessionId, Timeline};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::clock::SECOND_MS;
use crate::theme::media_page::{SEEK_PRESS, TIME_GAP, TIMELINE as HEIGHT, TIMELINE_GAP};
use crate::theme::typography::CAPTION;
use crate::ui::{Id, Label, Slider, Tone, Ui, Value};

pub(super) const TIMELINE: Id = MEDIA.child("timeline");
const PASSED: Id = MEDIA.child("passed");
const LENGTH: Id = MEDIA.child("length");

/// The slider counts in seconds: a long film in milliseconds has more of
/// them than the number behind a slider can tell apart.
const STEP: f32 = 1.0;

fn seconds(ms: u64) -> f32 {
    ms as f32 / SECOND_MS as f32
}

/// Where a session is and how long it is, from the start of its timeline.
struct Passed {
    at_ms: u64,
    length_ms: u64,
}

fn passed(session: &Session, timeline: &Timeline, cx: &Context<'_>) -> Option<Passed> {
    let length_ms = timeline.duration_ms()?;
    let media = cx.models.media?;
    let at = media.position_ms(session.id(), cx.now_ms())?;
    Some(Passed {
        at_ms: at.saturating_sub(timeline.start_ms()).min(length_ms),
        length_ms,
    })
}

/// The room the timeline takes along the bottom of `area`, after the room
/// above it. A player that says nothing about its length, as a live
/// stream, has none.
pub(super) fn split(area: Rect, cx: &Context<'_>, session: &Session) -> (Rect, Option<Rect>) {
    let known = session.timeline();
    if known.is_none_or(|timeline| passed(session, timeline, cx).is_none()) {
        return (area, None);
    }
    let (above, row) = area.split_bottom(HEIGHT, TIMELINE_GAP);
    (above, Some(row))
}

/// Draws the timeline in the `row` that [`split`] gave it.
pub(super) fn draw(ui: &mut Ui<'_>, row: Rect, cx: &Context<'_>, session: &Session) -> Result<()> {
    let known = session
        .timeline()
        .and_then(|timeline| Some((timeline, passed(session, timeline, cx)?)));
    let Some((timeline, Passed { at_ms, length_ms })) = known else {
        return Ok(());
    };
    let style = text::frame(ui, CAPTION).tabular();
    let (at, length) = (format::elapsed(at_ms), format::elapsed(length_ms));
    // Both times get the room of the longer one, so the slider keeps its
    // place while the time grows.
    let width = text::width(ui, &length, style)?.max(text::width(ui, &at, style)?);
    let (first, rest) = row.split_left(width, TIME_GAP);
    let (bar, last) = rest.split_right(width, TIME_GAP);
    let quiet = |text| Label::new(text).style(style).tone(Tone::Secondary);
    ui.label(first, quiet(&at).id(PASSED))?;
    ui.label(last, quiet(&length).id(LENGTH).trailing())?;
    let name = Text::MediaTimeline.get(cx.lang);
    let steerable = session.playback().controls.has(Control::Seek);
    if steerable && timeline.seek_range().is_some() {
        let slider = Slider::new(name, seconds(at_ms))
            .range(0.0, seconds(length_ms))
            .step(STEP);
        ui.slider(TIMELINE, bar, slider)?;
    } else {
        let done = at_ms as f32 / length_ms as f32;
        ui.progress_bar(TIMELINE, bar, name, Some(done))?;
    }
    wake(ui, cx, session, at_ms, length_ms);
    Ok(())
}

/// The time changes when the place crosses a whole second.
fn wake(ui: &mut Ui<'_>, cx: &Context<'_>, session: &Session, at_ms: u64, length_ms: u64) {
    let motion = session.motion();
    let held = cx.models.media.is_some_and(|media| media.scrub().is_some());
    if !motion.playing() || held || at_ms >= length_ms {
        return;
    }
    let left = if motion.rate() > 0.0 {
        SECOND_MS - at_ms % SECOND_MS
    } else {
        at_ms % SECOND_MS + 1
    };
    ui.wake_at(cx.env.now + left as f64 / SECOND_MS as f64 / motion.rate().abs());
}

/// Where on the player's own timeline `value` is.
fn place(cx: &Context<'_>, value: f32) -> Option<(SessionId, u64)> {
    let session = playing(cx)?;
    let timeline = session.timeline()?;
    if !session.playback().controls.has(Control::Seek) {
        return None;
    }
    let ms = f64::from(value.max(0.0)) * SECOND_MS as f64;
    let wanted = timeline.start_ms().saturating_add(ms.round() as u64);
    Some((session.id(), timeline.clamp_seek(wanted)?))
}

/// The slider was moved to `value`. `held` keeps where it was when the
/// user took hold of it, which is also where it returns to when the drag
/// is called off with Escape.
pub(super) fn adjust(
    held: &mut Option<f32>,
    value: f32,
    done: bool,
    cx: &Context<'_>,
    reply: &mut Reply<'_>,
) {
    let now = match reply.kit.frame().get(TIMELINE).map(|slider| slider.value) {
        Some(Value::Range { now, .. }) => now,
        _ => value,
    };
    let from = if done {
        held.take()
    } else {
        Some(*held.get_or_insert(now))
    };
    let effect = match from {
        Some(from) if done && value == from => MediaEffect::ScrubCancel,
        Some(_) => match place(cx, value) {
            Some((session, to_ms)) if done => MediaEffect::Seek { session, to_ms },
            Some((session, to_ms)) => MediaEffect::Scrub { session, to_ms },
            None => MediaEffect::ScrubCancel,
        },
        // Not held at all: a key. An arrow asks for one step of the
        // slider and gets a stride worth pressing it for.
        None => {
            let by = value - now;
            let value = if by.abs() <= STEP {
                now + by.signum() * SEEK_PRESS
            } else {
                value
            };
            match place(cx, value) {
                Some((session, to_ms)) => MediaEffect::Seek { session, to_ms },
                None => return,
            }
        }
    };
    reply.ask(Effect::MediaPage(effect));
}
