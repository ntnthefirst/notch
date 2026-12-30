//! The room of the open panel as the pages share it, and the two layout
//! helpers every page needs: zones side by side with hairlines between
//! them, and rows under each other that give way when text is large.

use crate::geometry::Rect;
use crate::theme::pages::{BAND, BAND_GAP, MARGIN, ZONE_GAP};
use crate::ui::Ui;
use crate::ui::layout::Insets;

/// The band along the top of the open panel `body`, where the page
/// switcher stands.
pub fn band(body: Rect) -> Rect {
    Rect::new(
        body.left(),
        body.top(),
        body.width(),
        BAND.min(body.height()),
    )
}

/// The room a page has in the open panel `body`.
pub fn page_area(body: Rect) -> Rect {
    body.inset(Insets::new(MARGIN, BAND + BAND_GAP, MARGIN, MARGIN))
}

/// Divides `area` into zones side by side: the first and the last as
/// wide as asked, the middle one taking the rest, with room for a
/// hairline between each two.
pub fn three_zones(area: Rect, first: f32, last: f32) -> [Rect; 3] {
    let gap = 2.0 * ZONE_GAP;
    let (left, rest) = area.split_left(first, gap);
    let (middle, right) = rest.split_right(last, gap);
    [left, middle, right]
}

/// Draws the hairline between two zones that lie side by side, in the
/// middle of the free space between them.
pub fn hairline_between(ui: &Ui<'_>, left: Rect, right: Rect) {
    let width = ui.hairline();
    let middle = (left.right() + right.left()) / 2.0;
    let line = Rect::new(
        ui.snap(middle - width / 2.0),
        left.top(),
        width,
        left.height(),
    );
    ui.painter().fill_rect(line, ui.palette().hairline);
}

/// One row of a column that may not have room for all its rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub height: f32,
    /// Free space above it, when a row stands above it.
    pub gap: f32,
    /// How easily it gives way: 0 always shows, and of the others the
    /// highest goes first.
    pub rank: u8,
}

impl Row {
    pub const fn new(height: f32, gap: f32, rank: u8) -> Self {
        Self { height, gap, rank }
    }

    /// A row that is not there this time: it takes no room.
    pub const NONE: Self = Self::new(0.0, 0.0, u8::MAX);

    const fn is_none(&self) -> bool {
        self.rank == u8::MAX
    }
}

/// How high `rows` are together, with the gaps between those that show.
fn height_of<const N: usize>(rows: &[Row; N], shown: &[bool; N]) -> f32 {
    let mut total = 0.0;
    let mut first = true;
    for (row, shown) in rows.iter().zip(shown) {
        if *shown {
            total += row.height + if first { 0.0 } else { row.gap };
            first = false;
        }
    }
    total
}

/// Places `rows` under each other from the top of `area`. When they do
/// not all fit, the rows with the highest rank are left out, one by one,
/// until the rest does. A row that is left out gets `None`. Rows of rank
/// 0 always show, also when the area is too small for them: give those
/// a height that fits.
pub fn stack<const N: usize>(area: Rect, rows: [Row; N]) -> [Option<Rect>; N] {
    let mut shown = rows.map(|row| !row.is_none());
    while height_of(&rows, &shown) > area.height() {
        let weakest = (0..N)
            .filter(|&index| shown[index] && rows[index].rank > 0)
            // The later of two rows of the same rank goes first.
            .max_by_key(|&index| (rows[index].rank, index));
        match weakest {
            Some(index) => shown[index] = false,
            None => break,
        }
    }
    let mut top = area.top();
    let mut first = true;
    let mut placed = [None; N];
    for index in 0..N {
        if !shown[index] {
            continue;
        }
        let row = rows[index];
        top += if first { 0.0 } else { row.gap };
        placed[index] = Some(Rect::new(area.left(), top, area.width(), row.height));
        top += row.height;
        first = false;
    }
    placed
}

/// How high the rows that [`stack`] placed are together.
pub fn stacked_height<const N: usize>(placed: &[Option<Rect>; N]) -> f32 {
    let top = placed
        .iter()
        .flatten()
        .map(Rect::top)
        .fold(f32::MAX, f32::min);
    let bottom = placed
        .iter()
        .flatten()
        .map(Rect::bottom)
        .fold(f32::MIN, f32::max);
    (bottom - top).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::home::{MEDIA_WIDTH, TILE_WIDTH, WEEK_WIDTH};
    use crate::theme::pages::{PAGE_HEIGHT, PAGE_WIDTH};
    use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH};

    const BODY: Rect = Rect::new(32.0, 0.0, OPEN_WIDTH, OPEN_HEIGHT);

    #[test]
    fn the_band_and_the_page_share_the_panel_without_touching() {
        let (band, page) = (band(BODY), page_area(BODY));
        assert_eq!(band, Rect::new(32.0, 0.0, 720.0, 36.0));
        assert_eq!(page, Rect::new(48.0, 40.0, PAGE_WIDTH, PAGE_HEIGHT));
        assert!(band.bottom() <= page.top());
        assert_eq!(page.bottom(), BODY.bottom() - MARGIN);
    }

    #[test]
    fn a_panel_that_is_still_small_leaves_a_page_no_room() {
        let small = Rect::new(0.0, 0.0, 208.0, 32.0);
        assert!(page_area(small).is_empty());
        assert_eq!(band(small).height(), 32.0);
    }

    #[test]
    fn three_zones_leave_room_for_a_hairline_between_each_two() {
        let [left, middle, right] = three_zones(page_area(BODY), MEDIA_WIDTH, TILE_WIDTH);
        assert_eq!(left.width(), MEDIA_WIDTH);
        assert_eq!(middle.width(), WEEK_WIDTH);
        assert_eq!(right.width(), TILE_WIDTH);
        assert_eq!(middle.left() - left.right(), 2.0 * ZONE_GAP);
        assert_eq!(right.left() - middle.right(), 2.0 * ZONE_GAP);
        assert_eq!(right.right(), page_area(BODY).right());
    }

    const AREA: Rect = Rect::new(10.0, 100.0, 80.0, 60.0);

    #[test]
    fn rows_that_fit_stand_under_each_other_with_their_gaps() {
        let rows = [
            Row::new(16.0, 0.0, 0),
            Row::new(20.0, 4.0, 1),
            Row::new(16.0, 4.0, 2),
        ];
        let placed = stack(AREA, rows);
        assert_eq!(placed[0], Some(Rect::new(10.0, 100.0, 80.0, 16.0)));
        assert_eq!(placed[1], Some(Rect::new(10.0, 120.0, 80.0, 20.0)));
        assert_eq!(placed[2], Some(Rect::new(10.0, 144.0, 80.0, 16.0)));
        assert_eq!(stacked_height(&placed), 60.0);
    }

    #[test]
    fn the_row_that_matters_least_gives_way_first() {
        let rows = [
            Row::new(36.0, 0.0, 2),
            Row::new(40.0, 4.0, 0),
            Row::new(16.0, 4.0, 1),
        ];
        let placed = stack(AREA, rows);
        // The first row goes, and the second starts at the top without
        // the gap that stood between them.
        assert_eq!(placed[0], None);
        assert_eq!(placed[1], Some(Rect::new(10.0, 100.0, 80.0, 40.0)));
        assert_eq!(placed[2], Some(Rect::new(10.0, 144.0, 80.0, 16.0)));
    }

    #[test]
    fn of_two_equal_rows_the_later_one_goes() {
        let rows = [Row::new(40.0, 0.0, 1), Row::new(40.0, 0.0, 1)];
        let placed = stack(AREA, rows);
        assert!(placed[0].is_some() && placed[1].is_none());
    }

    #[test]
    fn a_row_that_must_show_stays_and_one_that_is_absent_takes_no_room() {
        let rows = [Row::new(90.0, 0.0, 0), Row::NONE, Row::new(10.0, 4.0, 3)];
        let placed = stack(AREA, rows);
        assert_eq!(placed[0].map(|rect| rect.height()), Some(90.0));
        assert_eq!((placed[1], placed[2]), (None, None));
        let rows = [Row::NONE, Row::new(10.0, 4.0, 3)];
        assert_eq!(stack(AREA, rows)[1].map(|rect| rect.top()), Some(100.0));
    }
}
