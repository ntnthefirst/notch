//! The three large targets while files are dragged over the page: keep,
//! convert, to your phone.

use super::TRAY;
use crate::geometry::{Rect, Size};
use crate::icons::{self, Icon, Style};
use crate::pages::context::Context;
use crate::pages::text;
use crate::render::Result;
use crate::shelf::targets::{Area, DropZone, Hover, Layout, Target};
use crate::theme::kit::RIM_PX;
use crate::theme::tray_page::{
    TARGET_ASIDE, TARGET_GROWTH, TARGET_ICON, TARGET_LINE, TARGET_RADIUS, TARGET_WORD_GAP,
};
use crate::theme::typography::TITLE;
use crate::ui::{Id, Label, Role, Tone, Ui};

pub(super) const TARGETS: Id = TRAY.child("targets");

/// The element of `target`.
pub(super) const fn id_of(target: Target) -> Id {
    TARGETS.child(match target {
        Target::Keep => "keep",
        Target::Convert => "convert",
        Target::Phone => "phone",
    })
}

const fn icon_of(target: Target) -> Icon {
    match target {
        Target::Keep => Icon::Tray,
        Target::Convert => Icon::Convert,
        Target::Phone => Icon::Phone,
    }
}

/// Where the targets are when the page has `area`.
pub(super) fn layout(area: Rect) -> Layout {
    Layout::row(Area::new(
        area.left(),
        area.top(),
        area.width(),
        area.height(),
    ))
}

pub(super) fn draw(ui: &mut Ui<'_>, area: Rect, zone: &DropZone, cx: &Context<'_>) -> Result<()> {
    let layout = layout(area);
    for target in Target::ALL {
        let Area { origin, size } = layout.area(target);
        let rect = Rect { origin, size };
        draw_target(ui, ui.snap_rect(rect), target, zone, cx)?;
    }
    Ok(())
}

fn draw_target(
    ui: &mut Ui<'_>,
    rect: Rect,
    target: Target,
    zone: &DropZone,
    cx: &Context<'_>,
) -> Result<()> {
    let id = id_of(target);
    let title = target.title().get(cx.lang);
    let look = zone.look(target);
    ui.group(id, Role::Group, rect, title, |ui| {
        let over = ui.levels(id, look == Hover::Over).on.clamp(0.0, 1.0);
        let aside = ui.levels(id.child("aside"), look == Hover::Aside).on;
        let opacity = 1.0 - (1.0 - TARGET_ASIDE) * aside.clamp(0.0, 1.0);
        let painter = ui.painter();
        painter.translucent(rect, opacity, || {
            surface(ui, rect, over);
            let style = text::name(ui, TITLE);
            let line = text::line(ui, style);
            let height = TARGET_ICON + TARGET_WORD_GAP + line;
            let column = ui.snap_rect(rect.centered(Size::new(rect.width(), height)));
            let (top, word) = column.split_top(TARGET_ICON, TARGET_WORD_GAP);
            let square = top.centered(Size::new(TARGET_ICON, TARGET_ICON));
            painter.scaled(square.center(), 1.0 + TARGET_GROWTH * over, || {
                draw_icon(ui, square, icon_of(target), over)
            })?;
            let label = Label::new(title).style(style).centered();
            ui.label(word, label.id(id.child("word")))?;
            Ok(())
        })
    })
}

/// The glass of a target, with a line in the accent around the one a
/// drop lands on.
fn surface(ui: &Ui<'_>, rect: Rect, over: f32) {
    let (painter, palette) = (ui.painter(), ui.palette());
    let fill = palette.fill.mix(palette.fill_pressed, over);
    painter.fill_rounded(rect, TARGET_RADIUS, fill);
    let line = |width: f32, color| {
        let inside = rect.grown(-width / 2.0);
        painter.stroke_rounded(inside, TARGET_RADIUS - width / 2.0, width, color);
    };
    line(ui.hairline() * RIM_PX, palette.rim);
    if over > 0.0 {
        line(TARGET_LINE, palette.accent.faded(over));
    }
}

fn draw_icon(ui: &mut Ui<'_>, square: Rect, icon: Icon, over: f32) -> Result<()> {
    if over <= 0.0 {
        return ui.icon(square, icon, Style::Outline, Tone::Secondary);
    }
    let palette = ui.palette();
    let ink = palette.text_secondary.mix(palette.accent, over);
    icons::paint(ui.painter().canvas(), icon, square, ink, Style::Filled)
}
