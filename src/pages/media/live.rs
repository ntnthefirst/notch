//! The frame for the live picture of the window that plays, and looking
//! closer at it: the wheel and two buttons zoom, dragging and the arrow
//! keys move.
//!
//! The picture itself is no part of what the page draws. Windows lays it
//! over the frame, as [`crate::live_view`] describes; the page says where
//! the frame is by the rectangle of [`VIDEO`], and keeps clear of it.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::input::Wheel;
use super::{Live, MEDIA, MediaEffect};
use crate::geometry::{Point, Rect, Size};
use crate::icons::{Icon, Style};
use crate::live_view::{View, size_of};
use crate::media::Session;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{ICON_BUTTON, SPACE_TIGHT, STATE_ICON};
use crate::theme::live_view::{PAN_PRESS, ZOOM_NOTCH, ZOOM_PRESS};
use crate::theme::media::WHEEL_NOTCH;
use crate::theme::media_page::LIVE_RADIUS;
use crate::ui::{Button, Id, Key, Phase, Pointed, Role, Status, Stroke, Symbol, Tone, Ui};

/// The frame. The app lays the live picture over the rectangle of this
/// element.
pub const VIDEO: Id = MEDIA.child("live");

const FAILED: Id = MEDIA.child("live-failed");
pub(super) const WATCH: Id = MEDIA.child("watch");
pub(super) const CLOSER: Id = MEDIA.child("closer");
pub(super) const FURTHER: Id = MEDIA.child("further");

pub(super) const BUTTONS_HEIGHT: f32 = ICON_BUTTON;

pub(super) fn draw(
    ui: &mut Ui<'_>,
    frame: Rect,
    cx: &Context<'_>,
    session: &Session,
) -> Result<()> {
    let frame = ui.snap_rect(frame);
    let palette = ui.palette();
    let levels = ui.levels(VIDEO, false);
    ui.focus_ring(frame, LIVE_RADIUS, levels.focus, false);
    let painter = ui.painter();
    painter.fill_rounded(frame, LIVE_RADIUS, palette.fill);
    let line = ui.hairline();
    painter.stroke_rounded(frame.grown(-line / 2.0), LIVE_RADIUS, line, palette.rim);
    if let Live::Failed(sentence) = cx.models.around.live {
        return ui.status(FAILED, frame, Status::failed(sentence, ""));
    }
    let name = format!(
        "{} {}",
        Text::LivePicture.get(cx.lang),
        session.track().title
    );
    ui.record(VIDEO, Role::Viewport, frame).name(name.trim());
    // Only seen until Windows has laid the picture over it.
    let square = frame.centered(Size::new(STATE_ICON, STATE_ICON));
    ui.icon(square, Icon::Video, Style::Outline, Tone::Tertiary)
}

/// Draws the buttons at the top right of `area`, and returns how wide
/// they are together. Nothing when there is no window to watch.
pub(super) fn buttons(ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>) -> Result<Option<f32>> {
    let live = cx.models.around.live;
    if live == Live::None {
        return Ok(None);
    }
    let place = |index: usize| {
        let from = (index + 1) as f32 * ICON_BUTTON + index as f32 * SPACE_TIGHT;
        Rect::new(area.right() - from, area.top(), ICON_BUTTON, ICON_BUTTON)
    };
    let Live::Shown { view, .. } = live else {
        watch(ui, place(0), cx, live.is_open())?;
        return Ok(Some(ICON_BUTTON));
    };
    let further = Button::new(Text::LiveFurther.get(cx.lang)).disabled(view.is_whole());
    ui.icon_button(FURTHER, place(2), further, Icon::Minus)?;
    let closer = Button::new(Text::LiveCloser.get(cx.lang)).disabled(view.is_closest());
    ui.icon_button(CLOSER, place(1), closer, Icon::Add)?;
    watch(ui, place(0), cx, true)?;
    Ok(Some(area.right() - place(2).left()))
}

fn watch(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>, on: bool) -> Result<()> {
    let button = Button::new(Text::OfferSmallScreen.get(cx.lang)).toggled(on);
    ui.icon_button(WATCH, rect, button, Symbol::Icon(Icon::Pip))
}

/// What there is to look at, how, and in which frame.
struct Seen {
    view: View,
    source: Size,
    frame: Rect,
}

fn seen(cx: &Context<'_>, reply: &Reply<'_>) -> Option<Seen> {
    let Live::Shown { view, source } = cx.models.around.live else {
        return None;
    };
    let frame = reply.kit.frame().get(VIDEO)?.rect;
    Some(Seen {
        view,
        source: size_of(source),
        frame,
    })
}

/// Asks for another view, when it is another one.
fn look(seen: &Seen, view: View, reply: &mut Reply<'_>) {
    if view != seen.view {
        reply.ask(Effect::MediaPage(MediaEffect::LookAt(view)));
    }
}

fn zoom(factor: f32, at: Option<Point>, cx: &Context<'_>, reply: &mut Reply<'_>) {
    if let Some(seen) = seen(cx, reply) {
        let at = at.unwrap_or(seen.frame.center());
        let view = seen.view.zoomed(factor, at, seen.source, seen.frame);
        look(&seen, view, reply);
    }
}

/// A button was used. Returns whether it is one of these.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    match id {
        WATCH => {
            let effect = if cx.models.around.live.is_open() {
                MediaEffect::StopLive
            } else {
                MediaEffect::WatchLive
            };
            reply.ask(Effect::MediaPage(effect));
        }
        CLOSER => zoom(ZOOM_PRESS, None, cx, reply),
        FURTHER => zoom(1.0 / ZOOM_PRESS, None, cx, reply),
        _ => return false,
    }
    true
}

/// The picture is dragged. `last` keeps where the pointer was before.
pub(super) fn drag(
    last: &mut Option<Point>,
    pointed: Pointed,
    cx: &Context<'_>,
    reply: &mut Reply<'_>,
) {
    let from = match pointed.phase {
        Phase::Down => None,
        Phase::Drag | Phase::Up => *last,
    };
    *last = (pointed.phase != Phase::Up).then_some(pointed.at);
    if let (Some(from), Some(seen)) = (from, seen(cx, reply)) {
        let (dx, dy) = (pointed.at.x - from.x, pointed.at.y - from.y);
        let view = seen.view.moved(dx, dy, seen.source, seen.frame);
        look(&seen, view, reply);
    }
}

/// The wheel over the picture zooms at the pointer. Returns whether it
/// was over it.
pub(super) fn wheel(wheel: Wheel, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let over = seen(cx, reply).is_some_and(|seen| seen.frame.contains(wheel.at));
    if !over || wheel.is_sideways() || wheel.dy == 0 {
        return false;
    }
    let notches = wheel.dy as f32 / WHEEL_NOTCH as f32;
    zoom(ZOOM_NOTCH.powf(notches), Some(wheel.at), cx, reply);
    true
}

/// An arrow key with the keyboard on the picture looks further that way.
pub(super) fn key(stroke: Stroke, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    if reply.kit.interaction().focused() != Some(VIDEO) {
        return false;
    }
    let Some(seen) = seen(cx, reply) else {
        return false;
    };
    let (across, down) = match stroke.key {
        Key::Left => (1.0, 0.0),
        Key::Right => (-1.0, 0.0),
        Key::Up => (0.0, 1.0),
        Key::Down => (0.0, -1.0),
        _ => return false,
    };
    let view = seen.view.moved(
        across * PAN_PRESS * seen.frame.width(),
        down * PAN_PRESS * seen.frame.height(),
        seen.source,
        seen.frame,
    );
    look(&seen, view, reply);
    true
}
