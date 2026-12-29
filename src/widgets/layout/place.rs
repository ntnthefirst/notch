//! Where each element goes: how much height it asks for, and what it puts
//! in the box it gets.

use crate::theme::widgets::{
    BAR_HEIGHT, BAR_LABEL_PERCENT, BUTTON_HEIGHT, BUTTON_PADDING, CELL_MIN_WIDTH, CHART_MAX_HEIGHT,
    CHART_MIN_HEIGHT, CHECK_SIZE, ELEMENT_GAP, GRID, INNER_GAP, LINE_BODY, LINE_CAPTION,
    LINE_VALUE, LIST_ROW, LIST_VALUE_PERCENT, RING_DIAMETER, RING_STROKE, RING_TEXT_INSET,
};
use crate::widgets::model::{
    Amount, Button, ButtonAction, Element, List, ListItem, Progress, Ring, Row, Stat, TextBlock,
    TextStyle,
};
use crate::widgets::template::Template;

use super::{Align, Hit, HitAction, Item, Layout, Rect, Role, TextRun, View, chart};

/// The height an element asks for. It cannot be shown in less than `min`,
/// wants `ideal`, and can use up to `max`. Between `min` and `ideal` it
/// grows in whole steps, such as one more line or one more row.
#[derive(Clone, Copy)]
struct Wants {
    min: f32,
    ideal: f32,
    max: f32,
    step: f32,
}

impl Wants {
    const fn fixed(height: f32) -> Self {
        Self {
            min: height,
            ideal: height,
            max: height,
            step: GRID,
        }
    }

    /// Whether the element can use more than it asks for, as a chart can.
    fn stretches(self) -> bool {
        self.max > self.ideal
    }

    /// The height this element uses of `offered`.
    fn fit(self, offered: f32) -> f32 {
        if offered >= self.ideal {
            whole(offered.min(self.max), GRID)
        } else {
            self.min + whole(offered - self.min, self.step)
        }
    }
}

/// The largest multiple of `step` that fits in `space`.
fn whole(space: f32, step: f32) -> f32 {
    (space / step).floor().max(0.0) * step
}

/// Stacks elements in `area`, top to bottom. The ones that do not fit, from
/// the first that does not, are left out.
pub(super) fn column(elements: &[Element], area: Rect, view: &View<'_>, out: &mut Layout) {
    let mut shown: Vec<(&Element, Wants, f32)> = Vec::new();
    let mut used = 0.0;
    for element in elements {
        let wants = wants(element, area.width);
        let gap = if shown.is_empty() { 0.0 } else { ELEMENT_GAP };
        if used + gap + wants.min > area.height {
            break;
        }
        used += gap + wants.min;
        shown.push((element, wants, wants.min));
    }
    out.hidden += elements.len() - shown.len();

    // First everything grows to what it wants, in order. What is left
    // after that is shared by the elements that can use more.
    let mut left = area.height - used;
    for (_, wants, height) in &mut shown {
        let more = whole(wants.ideal - *height, wants.step).min(whole(left, wants.step));
        *height += more;
        left -= more;
    }
    let mut stretchy = shown.iter().filter(|(_, w, _)| w.stretches()).count();
    for (_, wants, height) in &mut shown {
        if wants.stretches() {
            let more = whole(left / stretchy as f32, GRID).min(wants.max - *height);
            *height += more;
            left -= more;
            stretchy -= 1;
        }
    }

    let mut y = area.y;
    for (element, _, height) in shown {
        place(element, Rect::new(area.x, y, area.width, height), view, out);
        y += height + ELEMENT_GAP;
    }
}

fn wants(element: &Element, width: f32) -> Wants {
    match element {
        Element::Text(block) => {
            let line = role(block.style).line_height();
            Wants {
                min: line,
                ideal: line * f32::from(block.lines),
                max: line * f32::from(block.lines),
                step: line,
            }
        }
        Element::Stat(stat) => Wants::fixed(LINE_VALUE + above(stat.label.is_some())),
        Element::Progress(bar) => {
            let line = bar.label.is_some() || bar.text.is_some();
            Wants::fixed(BAR_HEIGHT + if line { LINE_CAPTION + INNER_GAP } else { 0.0 })
        }
        Element::Ring(ring) => {
            let label = ring.label.is_some();
            Wants::fixed(RING_DIAMETER + if label { INNER_GAP + LINE_CAPTION } else { 0.0 })
        }
        Element::List(list) => Wants {
            min: LIST_ROW,
            ideal: LIST_ROW * list.items.len() as f32,
            max: LIST_ROW * list.items.len() as f32,
            step: LIST_ROW,
        },
        Element::Chart(_) => Wants {
            min: CHART_MIN_HEIGHT,
            ideal: CHART_MIN_HEIGHT,
            max: CHART_MAX_HEIGHT,
            step: GRID,
        },
        Element::Button(_) => Wants::fixed(BUTTON_HEIGHT),
        Element::Row(row) => {
            let (count, cell) = cells(row.items.len(), width);
            let of_cells = row.items[..count].iter().map(|item| wants(item, cell));
            of_cells.fold(Wants::fixed(0.0), |all, one| Wants {
                min: all.min.max(one.min),
                ideal: all.ideal.max(one.ideal),
                max: all.max.max(one.max),
                step: GRID,
            })
        }
    }
}

/// The height of a caption line above something, when there is one.
const fn above(present: bool) -> f32 {
    if present { LINE_CAPTION } else { 0.0 }
}

const fn role(style: TextStyle) -> Role {
    match style {
        TextStyle::Body => Role::Body,
        TextStyle::Caption => Role::Caption,
        TextStyle::Heading => Role::Heading,
    }
}

/// How many cells of a row fit in `width`, and how wide each is. Cells
/// share the width equally; when they would get too narrow the last ones
/// are left out.
fn cells(count: usize, width: f32) -> (usize, f32) {
    let mut count = count.max(1);
    loop {
        let gaps = ELEMENT_GAP * (count - 1) as f32;
        let cell = whole((width - gaps) / count as f32, GRID);
        if cell >= CELL_MIN_WIDTH || count == 1 {
            return (count, cell);
        }
        count -= 1;
    }
}

fn place(element: &Element, rect: Rect, view: &View<'_>, out: &mut Layout) {
    match element {
        Element::Text(block) => text_block(block, rect, view, out),
        Element::Stat(stat) => self::stat(stat, rect, view, out),
        Element::Progress(bar) => progress(bar, rect, view, out),
        Element::Ring(ring) => self::ring(ring, rect, view, out),
        Element::List(list) => self::list(list, rect, view, out),
        Element::Chart(chart) => out.items.push(chart::item(chart, rect, view.data)),
        Element::Button(button) => self::button(button, rect, view, out),
        Element::Row(row) => self::row(row, rect, view, out),
    }
}

/// Adds one line of text, or more for a text block.
fn run(
    template: &Template,
    rect: Rect,
    role: Role,
    align: Align,
    view: &View<'_>,
    out: &mut Layout,
) {
    let rendered = template.render(view.data, view.lang);
    let lines = (rect.height / role.line_height()).floor().max(1.0) as u8;
    out.items.push(Item::Text(TextRun {
        rect,
        text: rendered.text,
        unit: None,
        role,
        align,
        lines,
        missing: rendered.missing,
    }));
}

fn text_block(block: &TextBlock, rect: Rect, view: &View<'_>, out: &mut Layout) {
    run(
        &block.text,
        rect,
        role(block.style),
        Align::Start,
        view,
        out,
    );
}

fn stat(stat: &Stat, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let mut y = rect.y;
    if let Some(label) = &stat.label {
        let line = Rect::new(rect.x, y, rect.width, LINE_CAPTION);
        run(label, line, Role::Caption, Align::Start, view, out);
        y += LINE_CAPTION;
    }
    let value = stat.value.render(view.data, view.lang);
    let unit = stat
        .unit
        .as_ref()
        .map(|unit| unit.render(view.data, view.lang));
    out.items.push(Item::Text(TextRun {
        rect: Rect::new(rect.x, y, rect.width, LINE_VALUE),
        text: value.text,
        unit: unit.map(|unit| unit.text),
        role: Role::Value,
        align: Align::Start,
        lines: 1,
        missing: value.missing,
    }));
}

fn progress(bar: &Progress, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let mut y = rect.y;
    if bar.label.is_some() || bar.text.is_some() {
        // With both, the text at the end takes its share and the label
        // gets the rest; alone, either one has the whole line.
        let end = match (&bar.label, &bar.text) {
            (Some(_), Some(_)) => whole(rect.width * (100.0 - BAR_LABEL_PERCENT) / 100.0, GRID),
            (None, Some(_)) => rect.width,
            _ => 0.0,
        };
        if let Some(label) = &bar.label {
            let gap = if end > 0.0 { INNER_GAP } else { 0.0 };
            let line = Rect::new(rect.x, y, rect.width - end - gap, LINE_CAPTION);
            run(label, line, Role::Caption, Align::Start, view, out);
        }
        if let Some(text) = &bar.text {
            let line = Rect::new(rect.right() - end, y, end, LINE_CAPTION);
            run(text, line, Role::Caption, Align::End, view, out);
        }
        y += LINE_CAPTION + INNER_GAP;
    }
    out.items.push(Item::Bar {
        rect: Rect::new(rect.x, y, rect.width, BAR_HEIGHT),
        fraction: fraction(&bar.value, bar.max, view),
    });
}

fn ring(ring: &Ring, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let x = rect.x + whole((rect.width - RING_DIAMETER) / 2.0, GRID);
    let circle = Rect::new(x, rect.y, RING_DIAMETER, RING_DIAMETER);
    out.items.push(Item::Ring {
        rect: circle,
        stroke: RING_STROKE,
        fraction: fraction(&ring.value, ring.max, view),
    });
    if let Some(text) = &ring.text {
        let inside = Rect::new(
            circle.x + RING_TEXT_INSET,
            circle.y + (RING_DIAMETER - LINE_CAPTION) / 2.0,
            RING_DIAMETER - 2.0 * RING_TEXT_INSET,
            LINE_CAPTION,
        );
        run(text, inside, Role::Caption, Align::Center, view, out);
    }
    if let Some(label) = &ring.label {
        let y = circle.bottom() + INNER_GAP;
        let line = Rect::new(rect.x, y, rect.width, LINE_CAPTION);
        run(label, line, Role::Caption, Align::Center, view, out);
    }
}

/// How full a bar or a ring is, from 0 to 1. Nothing when the number is
/// not in the data.
fn fraction(amount: &Amount, max: f64, view: &View<'_>) -> Option<f32> {
    let value = match amount {
        Amount::Fixed(value) => Some(*value),
        Amount::Path(path) => view
            .data
            .and_then(|data| data.lookup(path))
            .and_then(crate::json::Value::as_f64),
    }?;
    let share = value / max;
    share.is_finite().then(|| share.clamp(0.0, 1.0) as f32)
}

fn list(list: &List, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let rows = ((rect.height / LIST_ROW).floor() as usize).min(list.items.len());
    out.hidden += list.items.len() - rows;
    for (index, item) in list.items[..rows].iter().enumerate() {
        let y = rect.y + LIST_ROW * index as f32;
        list_row(item, Rect::new(rect.x, y, rect.width, LIST_ROW), view, out);
    }
}

fn list_row(item: &ListItem, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let mut x = rect.x;
    if let Some(name) = &item.check {
        let inset = (LIST_ROW - CHECK_SIZE) / 2.0;
        out.items.push(Item::Check {
            rect: Rect::new(x, rect.y + inset, CHECK_SIZE, CHECK_SIZE),
            ticked: view.ticks.is_ticked(name),
        });
        // The whole row is the target: a box of 12 px is hard to hit.
        out.hits.push(Hit {
            rect,
            action: HitAction::Toggle(name.clone()),
        });
        x += CHECK_SIZE + INNER_GAP;
    }
    let mut end = rect.right();
    if let Some(value) = &item.value {
        let width = whole(rect.width * LIST_VALUE_PERCENT / 100.0, GRID);
        end -= width;
        let cell = Rect::new(end, rect.y, width, LIST_ROW);
        run(value, cell, Role::Body, Align::End, view, out);
        end -= INNER_GAP;
    }
    let label = Rect::new(x, rect.y, end - x, LINE_BODY);
    run(&item.label, label, Role::Body, Align::Start, view, out);
}

fn button(button: &Button, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let shape = Rect::new(rect.x, rect.y, rect.width, BUTTON_HEIGHT);
    out.items.push(Item::Button { rect: shape });
    let label = Rect::new(
        shape.x + BUTTON_PADDING,
        shape.y + (BUTTON_HEIGHT - LINE_BODY) / 2.0,
        shape.width - 2.0 * BUTTON_PADDING,
        LINE_BODY,
    );
    run(&button.label, label, Role::Button, Align::Center, view, out);
    out.hits.push(Hit {
        rect: shape,
        action: match &button.action {
            ButtonAction::Open(link) => HitAction::Open(link.clone()),
            ButtonAction::Report(name) => HitAction::Report(name.clone()),
        },
    });
}

fn row(row: &Row, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let (count, cell) = cells(row.items.len(), rect.width);
    out.hidden += row.items.len() - count;
    for (index, item) in row.items[..count].iter().enumerate() {
        let x = rect.x + (cell + ELEMENT_GAP) * index as f32;
        let height = wants(item, cell).fit(rect.height);
        place(item, Rect::new(x, rect.y, cell, height), view, out);
    }
}
