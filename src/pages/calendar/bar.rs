//! What an event says about itself, line under line beside the slim bar
//! in the colour of its calendar.

use crate::geometry::Rect;
use crate::pages::layout::{Row, stack};
use crate::render::Result;
use crate::theme::calendar_page::{BAR, BAR_GAP};
use crate::theme::color::Color;
use crate::ui::{Id, Label, Ui};

/// Where the lines beside the bar go.
pub(super) fn beside(rect: Rect) -> Rect {
    rect.split_left(BAR, BAR_GAP).1
}

/// Draws the lines there is room for in `rect`, with a bar as high as
/// they are. The lines are named under `id`.
pub(super) fn draw<const N: usize>(
    ui: &mut Ui<'_>,
    rect: Rect,
    id: Id,
    colour: Color,
    rows: [Row; N],
    labels: [Label<'_>; N],
) -> Result<()> {
    let placed = stack(beside(rect), rows);
    let ends = placed.iter().flatten().map(Rect::bottom);
    let end = ends.fold(rect.top(), f32::max);
    let bar = Rect::new(rect.left(), rect.top(), BAR, end - rect.top());
    ui.painter()
        .fill_rounded(ui.snap_rect(bar), BAR / 2.0, colour);
    for (index, (place, label)) in placed.into_iter().zip(labels).enumerate() {
        if let Some(place) = place {
            ui.label(place, label.id(id.child("words").item(index as u64)))?;
        }
    }
    Ok(())
}
