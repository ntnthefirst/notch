//! To your phone: the code to scan, a plain word about the connection,
//! and what went each way.

use std::path::PathBuf;

use super::model::{Link, Sharing, TrayEffect, TrayModel, View, name_of};
use super::tiles::icon_of;
use super::{TRAY, code};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::pages::context::Context;
use crate::pages::effect::{Effect, Reply};
use crate::pages::layout::{Row as Line, hairline_between, stack};
use crate::pages::{format, text};
use crate::render::Result;
use crate::shelf::kind::Kind;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, HEADER, ICON, ROW, SPACE, SPACE_TIGHT};
use crate::theme::pages::ZONE_GAP;
use crate::theme::tray_page::{CODE, CONTROL_GAP, SIZES_UP_TO, TRAFFIC_WIDTH, WARNING_LINES};
use crate::theme::typography::{BODY, CAPTION, TITLE};
use crate::ui::layout::Insets;
use crate::ui::{Button, Id, Label, Role, Row, Scroll, Status, Tone, Ui};

const SHARING: Id = TRAY.child("sharing");
pub const QR: Id = SHARING.child("code");
pub(super) const WARNING: Id = SHARING.child("warning");
pub(super) const STATE: Id = SHARING.child("state");
pub const STOP: Id = SHARING.child("stop");
pub const AGAIN: Id = SHARING.child("again");
const TRAFFIC: Id = SHARING.child("traffic");
const OFFERED: Id = TRAFFIC.child("offered");
const RECEIVED: Id = TRAFFIC.child("received");

/// The row of the received file at `index`.
pub(super) const fn received_id(index: usize) -> Id {
    RECEIVED.item(index as u64)
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    tray: &TrayModel<'_>,
    scroll: &mut Scroll,
    cx: &Context<'_>,
) -> Result<()> {
    let (left, right) = zone.split_right(TRAFFIC_WIDTH, 2.0 * ZONE_GAP);
    hairline_between(ui, left, right);
    invitation(ui, left, tray, cx)?;
    let (list, foot) = right.split_bottom(CONTROL, CONTROL_GAP);
    traffic(ui, list, &tray.sharing, scroll, cx)?;
    // There is nothing to stop any more after it ended or failed.
    let leave = match tray.sharing.stage {
        Link::Starting | Link::Open(_) => Text::PhoneStop,
        Link::Ended | Link::Failed(_) => Text::TrayBack,
    };
    ui.button(STOP, foot, Button::new(leave.get(cx.lang)))
}

/// The code with what to do beside it, or how sharing stands while there
/// is none.
fn invitation(ui: &mut Ui<'_>, zone: Rect, tray: &TrayModel<'_>, cx: &Context<'_>) -> Result<()> {
    let lang = cx.lang;
    let again = Text::PhoneAgain.get(lang);
    match tray.sharing.stage {
        Link::Open(matrix) => {
            let (card, words) = zone.split_left(CODE.min(zone.height()), ZONE_GAP);
            let card = card.centered(Size::new(card.width(), card.width()));
            code::draw(ui, QR, card, matrix, Text::PhoneCode.get(lang));
            explanation(ui, words, tray.problem, cx)
        }
        Link::Starting => ui.status(STATE, zone, Status::loading(Text::PhoneStarting.get(lang))),
        Link::Ended => {
            let hint = tray.problem.unwrap_or(Text::PhoneEndedHint.get(lang));
            let status = Status::empty(Text::PhoneEnded.get(lang), hint);
            let status = status.icon(Icon::Phone, Tone::Tertiary);
            ui.status(STATE, zone, status.action(AGAIN, again))
        }
        Link::Failed(reason) => {
            let title = Text::PhoneFailed.get(lang);
            let status = Status::failed(title, reason.get(lang)).icon(Icon::WifiOff, Tone::Warning);
            ui.status(STATE, zone, status.action(AGAIN, again))
        }
    }
}

/// What to do with the code, and what the user should know about the
/// connection. When large text leaves no room for all of it, that last
/// part stays.
fn explanation(ui: &mut Ui<'_>, zone: Rect, problem: Option<&str>, cx: &Context<'_>) -> Result<()> {
    let (style, small) = (text::name(ui, TITLE), text::frame(ui, CAPTION));
    let title = Text::PhoneScan.get(cx.lang);
    // Something that went wrong is news; the network is a hint.
    let (hint, tone, ranks) = match problem {
        Some(problem) => (problem, Tone::Warning, [2, 1]),
        None => (Text::PhoneSameWifi.get(cx.lang), Tone::Secondary, [1, 2]),
    };
    let warning = Text::PhoneNotEncrypted.get(cx.lang);
    let (line, small_line) = (text::line(ui, style), text::line(ui, small));
    let beside = zone.width() - ICON - SPACE;
    let title_lines = text::lines(ui, title, style, zone.width(), 2)?;
    let hint_lines = text::lines(ui, hint, small, zone.width(), 2)?;
    let lines = text::lines(ui, warning, small, beside, WARNING_LINES)?;
    let rows = [
        Line::new(title_lines as f32 * line, 0.0, ranks[0]),
        Line::new(hint_lines as f32 * small_line, SPACE_TIGHT, ranks[1]),
        Line::new(lines as f32 * small_line, SPACE, 0),
    ];
    let [first, second, _] = stack(zone, rows);
    if let Some(rect) = first {
        let label = Label::new(title).style(style).lines(title_lines);
        ui.label(rect, label.id(SHARING.child("title")))?;
    }
    if let Some(rect) = second {
        let label = Label::new(hint).style(small).tone(tone);
        ui.label(rect, label.lines(hint_lines).id(SHARING.child("hint")))?;
    }
    // The warning stands along the bottom, level with the buttons.
    let height = lines as f32 * small_line;
    let rect = Rect::new(zone.left(), zone.bottom() - height, zone.width(), height);
    let (mark, words) = rect.split_left(ICON, SPACE);
    let mark = Rect::new(mark.left(), mark.top(), ICON, small_line);
    let mark = mark.centered(Size::new(ICON, ICON));
    ui.icon(mark, Icon::LockOpen, Style::Outline, Tone::Warning)?;
    let label = Label::new(warning).style(small).tone(Tone::Secondary);
    ui.label(words, label.lines(lines).id(WARNING))?;
    Ok(())
}

/// What the phone sent, and under it what it can download.
fn traffic(
    ui: &mut Ui<'_>,
    zone: Rect,
    sharing: &Sharing<'_>,
    scroll: &mut Scroll,
    cx: &Context<'_>,
) -> Result<()> {
    let (offered, received) = (sharing.offered, sharing.received);
    if offered.is_empty() && received.is_empty() {
        let title = Text::PhoneNothingYet.get(cx.lang);
        let status = Status::empty(title, Text::PhoneNothingYetHint.get(cx.lang));
        return ui.status(TRAFFIC.child("nothing"), zone, status);
    }
    let sizes = Sizes::new(ui);
    let part = |rows: usize| {
        if rows == 0 {
            0.0
        } else {
            sizes.header + SPACE_TIGHT + rows as f32 * sizes.row
        }
    };
    let gap = if offered.is_empty() || received.is_empty() {
        0.0
    } else {
        SPACE
    };
    let length = part(offered.len()) + gap + part(received.len());
    let name = Text::PhoneTitle.get(cx.lang);
    ui.scroll_area(TRAFFIC, zone, name, scroll, length, |ui, content| {
        let (top, rest) = content.split_top(part(received.len()), gap);
        if !received.is_empty() {
            came_in(ui, [top, zone], sizes, sharing, cx)?;
        }
        if !offered.is_empty() {
            let rest = if received.is_empty() { content } else { rest };
            goes_out(ui, [rest, zone], sizes, sharing, cx)?;
        }
        Ok(())
    })
}

/// How high a header and a row are: as high as their text needs.
#[derive(Clone, Copy)]
struct Sizes {
    header: f32,
    row: f32,
    /// Whether a row has room for the size of its file beside the name.
    has_size: bool,
}

impl Sizes {
    fn new(ui: &Ui<'_>) -> Self {
        Self {
            header: HEADER.max(text::line(ui, CAPTION)),
            row: ROW.max(text::line(ui, BODY) + SPACE_TIGHT),
            has_size: ui.typesetter().text_scale() < SIZES_UP_TO,
        }
    }

    /// The rows under the header at the top of `area` that are in `view`,
    /// or one away from it.
    fn rows(self, area: Rect, view: Rect, count: usize) -> impl Iterator<Item = (usize, Rect)> {
        let (_, rows) = area.split_top(self.header, SPACE_TIGHT);
        let row = self.row;
        (0..count)
            .map(move |index| {
                let top = rows.top() + index as f32 * row;
                (index, Rect::new(rows.left(), top, rows.width(), row))
            })
            .filter(move |(_, rect)| {
                rect.bottom() >= view.top() - row && rect.top() <= view.bottom() + row
            })
    }
}

/// The files that came in: they can be opened and dragged out.
fn came_in(
    ui: &mut Ui<'_>,
    [area, view]: [Rect; 2],
    sizes: Sizes,
    sharing: &Sharing<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let title = Text::PhoneToPc.get(cx.lang);
    let header = area.split_top(sizes.header, 0.0).0;
    ui.section_header(header, title)?;
    ui.group(RECEIVED, Role::List, area, title, |ui| {
        for (index, rect) in sizes.rows(area, view, sharing.received.len()) {
            let file = &sharing.received[index];
            let name = name_of(&file.path);
            let size = format::file_size(cx.lang, file.bytes);
            let row = Row::new(&name)
                .icon(icon_of(Kind::of(&name, false)))
                .detail(&name);
            let row = if sizes.has_size {
                row.value(&size)
            } else {
                row
            };
            ui.row(received_id(index), rect, row)?;
        }
        Ok(())
    })
}

/// The files the phone can download, with a check on what it has.
fn goes_out(
    ui: &mut Ui<'_>,
    [area, view]: [Rect; 2],
    sizes: Sizes,
    sharing: &Sharing<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let title = Text::PhoneFromPc.get(cx.lang);
    let header = area.split_top(sizes.header, 0.0).0;
    ui.section_header(header, title)?;
    ui.group(OFFERED, Role::Group, area, title, |ui| {
        for (index, rect) in sizes.rows(area, view, sharing.offered.len()) {
            let file = &sharing.offered[index];
            draw_offered(
                ui,
                OFFERED.item(index as u64),
                rect,
                &file.name,
                file.fetched,
                cx,
            )?;
        }
        Ok(())
    })
}

/// A file that waits for the phone. There is nothing to do with it here,
/// so it is no row that lights up under the pointer.
fn draw_offered(
    ui: &mut Ui<'_>,
    id: Id,
    rect: Rect,
    name: &str,
    fetched: bool,
    cx: &Context<'_>,
) -> Result<()> {
    let inner = rect.inset(Insets::symmetric(SPACE, 0.0));
    let square = Size::new(ICON, ICON);
    let (mark, rest) = inner.split_left(ICON, SPACE);
    let (words, end) = rest.split_right(ICON, SPACE);
    let icon = icon_of(Kind::of(name, false));
    ui.icon(mark.centered(square), icon, Style::Outline, Tone::Secondary)?;
    ui.label(words, Label::new(name).id(id))?;
    if fetched {
        let place = end.centered(square);
        ui.record(id.child("fetched"), Role::Image, place)
            .name(Text::PhoneFetched.get(cx.lang));
        ui.icon(place, Icon::Check, Style::Outline, Tone::Positive)?;
    }
    Ok(())
}

/// The user used the element `id` of this view.
pub(super) fn act(id: Id, sharing: &Sharing<'_>, reply: &mut Reply<'_>) {
    let how = reply.how();
    let effect = if id == STOP {
        Some(TrayEffect::Show(View::Shelf))
    } else if id == AGAIN {
        Some(TrayEffect::ShareAgain)
    } else {
        let opens = how.key.is_some() || how.clicks == 2;
        let file = received_at(id, sharing).filter(|_| opens);
        file.map(|file| TrayEffect::Open(file.clone()))
    };
    reply.asks(effect.map(Effect::Tray));
}

/// The received file behind the row `id`.
pub(super) fn received_at<'a>(id: Id, sharing: &Sharing<'a>) -> Option<&'a PathBuf> {
    let files = sharing.received;
    let index = (0..files.len()).find(|index| received_id(*index) == id)?;
    files.get(index).map(|file| &file.path)
}
