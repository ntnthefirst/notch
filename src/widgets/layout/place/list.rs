//! The rows of a list: a box to tick, a label and a value.

use super::*;

pub(super) fn list(list: &List, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
    let height = row_height(list, room);
    let rows = ((rect.height / height).floor() as usize).min(list.items.len());
    out.hidden += list.items.len() - rows;
    for (index, item) in list.items[..rows].iter().enumerate() {
        let y = rect.y + height * index as f32;
        let row = Rect::new(rect.x, y, rect.width, height);
        list_row(item, row, view, room, out);
    }
}

fn list_row(item: &ListItem, rect: Rect, view: &View<'_>, room: Room, out: &mut Layout) {
    let mut x = rect.x;
    if let Some(name) = &item.check {
        let inset = (rect.height - CHECK_SIZE) / 2.0;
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
        // A line of text stands in the middle of the box of its row.
        let cell = Rect::new(end, rect.y, width, rect.height);
        run(value, cell, Role::Body, Align::End, view, room, out);
        end -= INNER_GAP;
    }
    let label = Rect::new(x, rect.y, end - x, rect.height);
    run(
        &item.label,
        label,
        Role::Body,
        Align::Start,
        view,
        room,
        out,
    );
}
