//! The elements of a card, from the boxes of its layout.

use super::Target;
use crate::geometry::{Point, Rect, Step, Subpath};
use crate::icons::{Icon, Style};
use crate::pages::text;
use crate::render::Result;
use crate::render::text::Fit;
use crate::theme::kit::{RADIUS_SMALL, SPACE_TIGHT};
use crate::theme::typography::{BODY, CAPTION, DISPLAY, TITLE};
use crate::theme::widgets::{CHART_BAR_CORNER, CHECK_CORNER, LINE_WIDTH};
use crate::theme::{Color, TextStyle};
use crate::ui::{Button, Id, Label, Role, Tone, Ui, Value};
use crate::widgets::board::Card;
use crate::widgets::layout::Role as Kind;
use crate::widgets::layout::{Align, HitAction, Item, Layout, Rect as CardBox, TextRun};
use crate::widgets::model::Accent;

/// The box of a layout, where the card stands on the panel.
fn at(origin: Point, b: CardBox) -> Rect {
    Rect::new(origin.x + b.x, origin.y + b.y, b.width, b.height)
}

/// The colour of the bars, rings and charts of a widget. A contrast theme
/// has one colour for that, whatever the widget asks for.
fn accent(ui: &Ui<'_>, accent: Accent) -> Color {
    let palette = ui.palette();
    if palette.ink_active.is_some() {
        palette.accent
    } else {
        accent.color(palette.is_light())
    }
}

/// The name of an element by what it does, for a widget that may have two
/// that do the same.
pub(super) fn element(card: Id, action: &HitAction, index: usize) -> Id {
    let (kind, what) = match action {
        HitAction::Open(url) => ("open", url.as_str()),
        HitAction::Report(name) => ("report", name.as_str()),
        HitAction::Toggle(name) => ("tick", name.as_str()),
    };
    card.child(kind).child(what).item(index as u64)
}

/// Draws everything on the card but its title.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    id: Id,
    origin: Point,
    card: &Card,
    layout: &Layout,
    targets: &mut Vec<Target>,
) -> Result<()> {
    for (index, hit) in layout.hits.iter().enumerate() {
        let element = element(id, &hit.action, index);
        if let HitAction::Toggle(name) = &hit.action {
            let rect = at(origin, hit.rect);
            let words = label_in(layout, hit.rect);
            tick_row(ui, element, rect, words, card.ticks.is_ticked(name));
        }
        targets.push(Target {
            element,
            widget: card.widget.id.clone(),
            action: hit.action.clone(),
        });
    }
    items(ui, id, origin, layout)
}

/// The words of the first item, which is the title.
fn title_of(layout: &Layout) -> &str {
    match layout.items.first() {
        Some(Item::Text(run)) => &run.text,
        _ => "",
    }
}

/// The text that stands in the next item, when it lies inside `shape`.
fn inside<'a>(shape: &Item, next: Option<&&'a Item>) -> Option<&'a TextRun> {
    match next {
        Some(Item::Text(run)) if shape.rect().contains(&run.rect) => Some(run),
        _ => None,
    }
}

/// The label of a row, when `value` is the value that stands before it.
fn row_label<'a>(value: &Item, next: Option<&&'a Item>) -> Option<&'a TextRun> {
    let (Item::Text(value), Some(Item::Text(label))) = (value, next) else {
        return None;
    };
    let row = value.role == Kind::Body
        && value.align == Align::End
        && label.align == Align::Start
        && label.rect.y == value.rect.y;
    row.then_some(label)
}

/// The boxes of a row's value and label. A value that does not fit takes
/// the room its label leaves free, which only the measured text can tell.
fn shared(
    ui: &Ui<'_>,
    value: Rect,
    run: &TextRun,
    label: Rect,
    name: &TextRun,
) -> Result<(Rect, Rect)> {
    let style = style(ui, Kind::Body);
    let short = text::width(ui, &run.text, style)? - value.width();
    let free = label.width() - text::width(ui, &name.text, style)?;
    let more = ui.snap(short.min(free).max(0.0));
    let value = Rect::new(
        value.left() - more,
        value.top(),
        value.width() + more,
        value.height(),
    );
    let label = Rect::new(
        label.left(),
        label.top(),
        label.width() - more,
        label.height(),
    );
    Ok((value, label))
}

/// The bars of a chart.
fn columns(ui: &Ui<'_>, origin: Point, bars: &[CardBox], color: Color) {
    for bar in bars {
        let bar = at(origin, *bar);
        let round = CHART_BAR_CORNER.min(bar.width() / 2.0);
        ui.painter().fill_rounded(bar, round, color);
    }
}

fn items(ui: &mut Ui<'_>, id: Id, origin: Point, layout: &Layout) -> Result<()> {
    let color = accent(ui, layout.accent);
    let title = title_of(layout);
    let mut buttons = layout
        .hits
        .iter()
        .enumerate()
        .filter(|(_, hit)| !matches!(hit.action, HitAction::Toggle(_)));
    // The first item is the title, which the card draws itself.
    let mut items = layout.items.iter().skip(1).peekable();
    let mut index = 0;
    while let Some(item) = items.next() {
        index += 1;
        let part = id.child("part").item(index);
        let rect = at(origin, item.rect());
        match item {
            Item::Text(run) => match row_label(item, items.peek()) {
                Some(label) => {
                    let (value, rest) = shared(ui, rect, run, at(origin, label.rect), label)?;
                    words(ui, part, value, run)?;
                    index += 1;
                    words(ui, id.child("part").item(index), rest, label)?;
                    items.next();
                }
                None => words(ui, part, rect, run)?,
            },
            Item::Bar { fraction, .. } => bar(ui, part, rect, title, *fraction, color),
            Item::Ring {
                stroke, fraction, ..
            } => {
                let figure = inside(item, items.peek());
                let name = figure.map_or(title, |run| &run.text);
                ring(ui, part, rect, name, (*fraction, *stroke), color);
                if let Some(run) = figure {
                    ring_text(ui, rect, run)?;
                    items.next();
                }
            }
            Item::Line { points, .. } => {
                let points = points
                    .iter()
                    .map(|p| Point::new(origin.x + p.x, origin.y + p.y));
                ui.record(part, Role::Image, rect).name(title);
                line(ui, rect, points, color)?;
            }
            Item::Bars { bars, .. } => {
                ui.record(part, Role::Image, rect).name(title);
                columns(ui, origin, bars, color);
            }
            Item::Check { ticked, .. } => check_box(ui, rect, *ticked)?,
            Item::Button { .. } => {
                let label = inside(item, items.next().as_ref()).map_or("", |run| &run.text);
                if let Some((index, hit)) = buttons.next() {
                    ui.button(element(id, &hit.action, index), rect, Button::new(label))?;
                }
            }
        }
    }
    Ok(())
}

/// The words of the row that `row` covers.
fn label_in(layout: &Layout, row: CardBox) -> &str {
    let inside = layout.items.iter().find_map(|item| match item {
        Item::Text(run) if row.contains(&run.rect) && run.align == Align::Start => Some(run),
        _ => None,
    });
    inside.map_or("", |run| run.text.as_str())
}

/// The surface of a row that can be ticked, under its box and its words.
fn tick_row(ui: &mut Ui<'_>, id: Id, rect: Rect, name: &str, ticked: bool) {
    ui.record(id, Role::ListItem, rect)
        .name(name)
        .value(Value::Toggle(ticked));
    let levels = ui.levels(id, false);
    let palette = ui.palette();
    let hover = palette.fill_hover.faded(levels.hover.clamp(0.0, 1.0));
    // Wider than the words, so the box does not touch its edge.
    let width = rect.width() + 2.0 * SPACE_TIGHT;
    let back = Rect::new(rect.left() - SPACE_TIGHT, rect.top(), width, rect.height());
    ui.painter().fill_rounded(back, RADIUS_SMALL, hover);
    ui.focus_ring(back, RADIUS_SMALL, levels.focus, true);
}

fn check_box(ui: &Ui<'_>, rect: Rect, ticked: bool) -> Result<()> {
    let palette = ui.palette();
    let painter = ui.painter();
    if ticked {
        painter.fill_rounded(rect, CHECK_CORNER, palette.accent_fill);
        crate::icons::paint(
            painter.canvas(),
            Icon::Check,
            rect,
            palette.on_accent,
            Style::Outline,
        )?;
    } else {
        let line = ui.hairline();
        painter.stroke_rounded(
            rect.grown(-line / 2.0),
            CHECK_CORNER,
            line,
            palette.text_tertiary,
        );
    }
    Ok(())
}

/// How the words of a layout are set.
fn style(ui: &Ui<'_>, kind: Kind) -> TextStyle {
    match kind {
        Kind::Title | Kind::Caption => text::frame(ui, CAPTION),
        Kind::Value => text::frame(ui, DISPLAY).tabular(),
        Kind::Heading => text::name(ui, TITLE),
        Kind::Body | Kind::Button => text::name(ui, BODY),
    }
}

fn words(ui: &mut Ui<'_>, id: Id, rect: Rect, run: &TextRun) -> Result<()> {
    let style = style(ui, run.role);
    let value_of_row = run.role == Kind::Body && run.align == Align::End;
    let tone = if run.missing {
        Tone::Tertiary
    } else if run.role == Kind::Caption || value_of_row {
        Tone::Secondary
    } else {
        Tone::Primary
    };
    let mut label = Label::new(&run.text)
        .style(style)
        .tone(tone)
        .lines(u32::from(run.lines))
        .id(id);
    label = match run.align {
        Align::Start => label,
        Align::Center => label.centered(),
        Align::End => label.trailing(),
    };
    let Some(unit) = run.unit.as_deref().filter(|unit| !unit.is_empty()) else {
        ui.label(rect, label)?;
        return Ok(());
    };
    // The unit stands on the line the figure stands on.
    let small = text::frame(ui, CAPTION);
    let beside = text::width(ui, unit, small)? + SPACE_TIGHT;
    let figure = text::width(ui, &run.text, style)?.min((rect.width() - beside).max(0.0));
    let (left, rest) = rect.split_left(figure, SPACE_TIGHT);
    ui.label(left, label)?;
    let height = text::line(ui, small);
    let drop = (rect.height() - height) * 0.75;
    let foot = Rect::new(rest.left(), rect.top() + drop, rest.width(), height);
    let label = Label::new(unit).style(small).tone(Tone::Secondary);
    ui.label(foot, label.id(id.child("unit")))?;
    Ok(())
}

fn share(fraction: Option<f32>) -> f32 {
    fraction.unwrap_or(0.0).clamp(0.0, 1.0)
}

fn progress(ui: &mut Ui<'_>, id: Id, rect: Rect, name: &str, fraction: Option<f32>) {
    let value = fraction.map_or(Value::None, |now| Value::Range {
        now,
        min: 0.0,
        max: 1.0,
        step: 0.0,
    });
    ui.record(id, Role::Progress, rect).name(name).value(value);
}

fn bar(ui: &mut Ui<'_>, id: Id, rect: Rect, name: &str, fraction: Option<f32>, color: Color) {
    progress(ui, id, rect, name, fraction);
    let palette = ui.palette();
    let round = rect.height() / 2.0;
    let painter = ui.painter();
    painter.fill_rounded(rect, round, palette.track);
    let line = ui.hairline();
    painter.stroke_rounded(rect.grown(-line / 2.0), round, line, palette.rim);
    let done = share(fraction);
    if done > 0.0 {
        let width = (rect.width() * done).max(rect.height());
        let filled = Rect::new(rect.left(), rect.top(), width, rect.height());
        painter.fill_rounded(filled, round, color);
    }
}

fn ring(
    ui: &mut Ui<'_>,
    id: Id,
    rect: Rect,
    name: &str,
    (fraction, stroke): (Option<f32>, f32),
    color: Color,
) {
    progress(ui, id, rect, name, fraction);
    let painter = ui.painter();
    let radius = (rect.width() - stroke) / 2.0;
    painter.stroke_circle(rect.center(), radius, stroke, ui.palette().track_line);
    // A canvas that cannot draw the arc leaves the groove.
    let _ = painter.arc(rect.center(), radius, 0.0, share(fraction), stroke, color);
}

/// The figure inside a ring. The ring does not grow, so neither does it.
fn ring_text(ui: &Ui<'_>, ring: Rect, run: &TextRun) -> Result<()> {
    let style = text::grown(ui, CAPTION, 1.0);
    let fit = Fit::lines(ring.width() - 2.0 * SPACE_TIGHT, 1).centered();
    let layout = ui.typesetter().layout(&run.text, style, fit)?;
    let size = layout.size();
    let origin = Point::new(
        ring.left() + SPACE_TIGHT,
        ui.snap(ring.center().y - size.height / 2.0),
    );
    let color = if run.missing {
        ui.palette().text_tertiary
    } else {
        ui.palette().text
    };
    ui.painter().text(&layout, origin, color);
    Ok(())
}

fn line(ui: &Ui<'_>, rect: Rect, points: impl Iterator<Item = Point>, color: Color) -> Result<()> {
    let painter = ui.painter();
    // Kept inside the box by half the width of the line.
    let half = LINE_WIDTH / 2.0;
    let mut points = points.map(|point| {
        let y = point.y.clamp(rect.top() + half, rect.bottom() - half);
        Point::new(point.x, y)
    });
    let Some(start) = points.next() else {
        // No numbers yet: the floor of the chart alone.
        let height = ui.hairline();
        let floor = Rect::new(rect.left(), rect.bottom() - height, rect.width(), height);
        painter.fill_rect(floor, ui.palette().track_line);
        return Ok(());
    };
    let steps: Vec<Step> = points.map(Step::Line).collect();
    if steps.is_empty() {
        painter.fill_circle(start, LINE_WIDTH, color);
        return Ok(());
    }
    let path = Subpath {
        start,
        steps: &steps,
        closed: false,
    };
    painter.canvas().stroke_path(&[path], LINE_WIDTH, color)
}
