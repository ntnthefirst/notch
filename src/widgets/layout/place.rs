//! Where each element goes: how much height it asks for, and what it puts
//! in the box it gets.

mod list;

use crate::theme::widgets::{
    BAR_HEIGHT, BAR_LABEL_PERCENT, BUTTON_HEIGHT, BUTTON_PADDING, CELL_MIN_WIDTH, CHART_MAX_HEIGHT,
    CHART_MIN_HEIGHT, CHECK_ROW, CHECK_SIZE, ELEMENT_GAP, GRID, INNER_GAP, LINE_BODY, LINE_CAPTION,
    LIST_ROW, LIST_VALUE_PERCENT, RING_DIAMETER, RING_STROKE, RING_TEXT_INSET,
};
use crate::widgets::model::{
    Amount, Button, ButtonAction, Element, List, ListItem, Progress, Ring, Row, Stat, TextBlock,
    TextStyle,
};
use crate::widgets::template::Template;

use super::{Align, Hit, HitAction, Item, Layout, Rect, Role, Room, TextRun, View, chart};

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
pub(super) fn column(
    elements: &[Element],
    area: Rect,
    view: &View<'_>,
    room: Room,
    out: &mut Layout,
) {
    let mut shown: Vec<(&Element, Wants, f32)> = Vec::new();
    let mut used = 0.0;
    for element in elements {
        let wants = wants(element, area.width, room);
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
        place(
            element,
            Rect::new(area.x, y, area.width, height),
            view,
            room,
            out,
        );
        y += height + ELEMENT_GAP;
    }
}

fn wants(element: &Element, width: f32, room: Room) -> Wants {
    match element {
        Element::Text(block) => {
            let line = room.line(role(block.style));
            Wants {
                min: line,
                ideal: line * f32::from(block.lines),
                max: line * f32::from(block.lines),
                step: line,
            }
        }
        Element::Stat(stat) => {
            Wants::fixed(room.line(Role::Value) + above(stat.label.is_some(), room))
        }
        Element::Progress(bar) => {
            let line = bar.label.is_some() || bar.text.is_some();
            let caption = room.line(Role::Caption);
            Wants::fixed(BAR_HEIGHT + if line { caption + INNER_GAP } else { 0.0 })
        }
        Element::Ring(ring) => {
            let label = ring.label.is_some();
            let caption = room.line(Role::Caption);
            Wants::fixed(RING_DIAMETER + if label { INNER_GAP + caption } else { 0.0 })
        }
        Element::List(list) => {
            let row = row_height(list, room);
            let all = row * list.items.len() as f32;
            Wants {
                min: row,
                ideal: all,
                max: all,
                step: row,
            }
        }
        Element::Chart(_) => Wants {
            min: CHART_MIN_HEIGHT,
            ideal: CHART_MIN_HEIGHT,
            max: CHART_MAX_HEIGHT,
            step: GRID,
        },
        Element::Button(_) => Wants::fixed(BUTTON_HEIGHT),
        Element::Row(row) => {
            let (count, cell) = cells(row.items.len(), width);
            let of_cells = row.items[..count]
                .iter()
                .map(|item| wants(item, cell, room));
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
fn above(present: bool, room: Room) -> f32 {
    if present {
        room.line(Role::Caption)
    } else {
        0.0
    }
}

/// The height of the rows of a list. All rows of one list are alike, so a
/// list with anything to tick has rows that are high enough to hit.
fn row_height(list: &List, room: Room) -> f32 {
    let ticked = list.items.iter().any(|item| item.check.is_some());
    let least = if ticked { CHECK_ROW } else { LIST_ROW };
    least.max(room.line(Role::Body))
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

fn place(element: &Element, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
    match element {
        Element::Text(block) => text_block(block, rect, view, room, out),
        Element::Stat(stat) => self::stat(stat, rect, view, room, out),
        Element::Progress(bar) => progress(bar, rect, view, room, out),
        Element::Ring(ring) => self::ring(ring, rect, view, room, out),
        Element::List(rows) => list::list(rows, rect, view, room, out),
        Element::Chart(chart) => out.items.push(chart::item(chart, rect, view.data)),
        Element::Button(button) => self::button(button, rect, view, out),
        Element::Row(row) => self::row(row, rect, view, room, out),
    }
}

/// Adds one line of text, or more for a text block.
fn run(
    template: &Template,
    rect: Rect,
    role: Role,
    align: Align,
    view: &View<'_>,
    room: Room,
    out: &mut Layout,
) {
    let rendered = template.render_in(view.data, view.lang, view.fahrenheit);
    let lines = (rect.height / room.line(role)).floor().max(1.0) as u8;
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

fn text_block(block: &TextBlock, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
    let role = role(block.style);
    run(&block.text, rect, role, Align::Start, view, room, out);
}

fn stat(stat: &Stat, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
    let mut y = rect.y;
    let caption = room.line(Role::Caption);
    if let Some(label) = &stat.label {
        let line = Rect::new(rect.x, y, rect.width, caption);
        run(label, line, Role::Caption, Align::Start, view, room, out);
        y += caption;
    }
    let value = stat.value.render_in(view.data, view.lang, view.fahrenheit);
    let unit = stat
        .unit
        .as_ref()
        .map(|unit| unit.render_in(view.data, view.lang, view.fahrenheit).text)
        // A value in degrees is converted, so its sign follows.
        .map(|unit| match unit.as_str() {
            "\u{b0}C" if view.fahrenheit && stat.value.in_degrees() => "\u{b0}F".to_owned(),
            _ => unit,
        });
    out.items.push(Item::Text(TextRun {
        rect: Rect::new(rect.x, y, rect.width, room.line(Role::Value)),
        text: value.text,
        unit,
        role: Role::Value,
        align: Align::Start,
        lines: 1,
        missing: value.missing,
    }));
}

fn progress(bar: &Progress, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
    let mut y = rect.y;
    let caption = room.line(Role::Caption);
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
            let line = Rect::new(rect.x, y, rect.width - end - gap, caption);
            run(label, line, Role::Caption, Align::Start, view, room, out);
        }
        if let Some(text) = &bar.text {
            let line = Rect::new(rect.right() - end, y, end, caption);
            run(text, line, Role::Caption, Align::End, view, room, out);
        }
        y += caption + INNER_GAP;
    }
    out.items.push(Item::Bar {
        rect: Rect::new(rect.x, y, rect.width, BAR_HEIGHT),
        fraction: fraction(&bar.value, bar.max, view),
    });
}

fn ring(ring: &Ring, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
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
        let fixed = Room::default();
        run(text, inside, Role::Caption, Align::Center, view, fixed, out);
    }
    if let Some(label) = &ring.label {
        let y = circle.bottom() + INNER_GAP;
        let line = Rect::new(rect.x, y, rect.width, room.line(Role::Caption));
        run(label, line, Role::Caption, Align::Center, view, room, out);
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

fn button(button: &Button, rect: Rect, view: &View<'_>, out: &mut Layout) {
    let shape = Rect::new(rect.x, rect.y, rect.width, BUTTON_HEIGHT);
    out.items.push(Item::Button { rect: shape });
    let label = Rect::new(
        shape.x + BUTTON_PADDING,
        shape.y + (BUTTON_HEIGHT - LINE_BODY) / 2.0,
        shape.width - 2.0 * BUTTON_PADDING,
        LINE_BODY,
    );
    let fixed = Room::default();
    run(
        &button.label,
        label,
        Role::Button,
        Align::Center,
        view,
        fixed,
        out,
    );
    out.hits.push(Hit {
        rect: shape,
        action: match &button.action {
            ButtonAction::Open(link) => HitAction::Open(link.clone()),
            ButtonAction::Report(name) => HitAction::Report(name.clone()),
        },
    });
}

fn row(row: &Row, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
    let (count, cell) = cells(row.items.len(), rect.width);
    out.hidden += row.items.len() - count;
    for (index, item) in row.items[..count].iter().enumerate() {
        let x = rect.x + (cell + ELEMENT_GAP) * index as f32;
        let height = wants(item, cell, room).fit(rect.height);
        place(item, Rect::new(x, rect.y, cell, height), view, room, out);
    }
}
