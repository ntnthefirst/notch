use super::*;

const AREA: Rect = Rect::new(10.0, 20.0, 200.0, 100.0);

#[test]
fn free_space_is_taken_from_each_side() {
    let inner = AREA.inset(Insets::new(1.0, 2.0, 3.0, 4.0));
    assert_eq!(inner, Rect::new(11.0, 22.0, 196.0, 94.0));
    assert_eq!(
        AREA.inset(Insets::all(8.0)),
        Rect::new(18.0, 28.0, 184.0, 84.0)
    );
    assert_eq!(
        AREA.inset(Insets::symmetric(10.0, 5.0)),
        Rect::new(20.0, 25.0, 180.0, 90.0)
    );
}

#[test]
fn more_free_space_than_room_leaves_nothing() {
    let inner = AREA.inset(Insets::all(500.0));
    assert!(inner.is_empty());
    assert_eq!((inner.width(), inner.height()), (0.0, 0.0));
}

#[test]
fn fixed_parts_keep_their_size_and_flexible_ones_share_the_rest() {
    let [icon, title, time] = row(
        AREA,
        8.0,
        [Track::Fixed(24.0), Track::Flex(1.0), Track::Fixed(40.0)],
    );
    assert_eq!(icon, Rect::new(10.0, 20.0, 24.0, 100.0));
    // 200 less two gaps of 8 and the fixed 64.
    assert_eq!(title, Rect::new(42.0, 20.0, 120.0, 100.0));
    assert_eq!(time, Rect::new(170.0, 20.0, 40.0, 100.0));
    assert_eq!(time.right(), AREA.right());
}

#[test]
fn flexible_parts_share_by_weight() {
    let [one, two] = row(AREA, 20.0, [Track::Flex(1.0), Track::Flex(2.0)]);
    assert_eq!(one.width(), 60.0);
    assert_eq!(two.width(), 120.0);
    assert_eq!(two.left(), one.right() + 20.0);
}

#[test]
fn a_column_stacks_from_the_top() {
    let [header, body, footer] = column(
        AREA,
        4.0,
        [Track::Fixed(24.0), Track::Flex(1.0), Track::Fixed(28.0)],
    );
    assert_eq!(header, Rect::new(10.0, 20.0, 200.0, 24.0));
    assert_eq!(body, Rect::new(10.0, 48.0, 200.0, 40.0));
    assert_eq!(footer, Rect::new(10.0, 92.0, 200.0, 28.0));
    assert_eq!(footer.bottom(), AREA.bottom());
}

#[test]
fn too_little_room_gives_the_flexible_parts_nothing() {
    let [fixed, flexible] = row(AREA, 8.0, [Track::Fixed(300.0), Track::Flex(1.0)]);
    assert_eq!(fixed.width(), 300.0);
    assert_eq!(flexible.width(), 0.0);
}

#[test]
fn careless_sizes_and_weights_do_no_harm() {
    let [gone, rest] = row(AREA, 0.0, [Track::Fixed(-5.0), Track::Flex(-1.0)]);
    assert_eq!((gone.width(), rest.width()), (0.0, 0.0));
    let empty: [Rect; 0] = row(AREA, 8.0, []);
    assert!(empty.is_empty());
}

#[test]
fn strips_are_cut_off_each_side() {
    let (left, rest) = AREA.split_left(30.0, 10.0);
    assert_eq!(
        (left.width(), rest.left(), rest.right()),
        (30.0, 50.0, 210.0)
    );
    let (rest, right) = AREA.split_right(30.0, 10.0);
    assert_eq!(
        (rest.right(), right.left(), right.right()),
        (170.0, 180.0, 210.0)
    );
    let (top, rest) = AREA.split_top(24.0, 4.0);
    assert_eq!(
        (top.height(), rest.top(), rest.bottom()),
        (24.0, 48.0, 120.0)
    );
    let (rest, bottom) = AREA.split_bottom(24.0, 4.0);
    assert_eq!(
        (rest.bottom(), bottom.top(), bottom.bottom()),
        (92.0, 96.0, 120.0)
    );
}

#[test]
fn a_grid_has_equal_cells_with_gaps_between() {
    let grid = Grid::new(AREA, 7, 5, 2.0, 5.0);
    let cell = grid.cell_size();
    assert_eq!(cell, Size::new(188.0 / 7.0, 16.0));
    assert_eq!(grid.cell(0, 0).origin, AREA.origin);
    let last = grid.cell(6, 4);
    assert!((last.right() - AREA.right()).abs() < 0.001);
    assert!((last.bottom() - AREA.bottom()).abs() < 0.001);
    let second = grid.cell(1, 1);
    assert!((second.left() - (grid.cell(0, 0).right() + 2.0)).abs() < 0.001);
    assert_eq!(second.top(), 41.0);
}

#[test]
fn a_span_covers_its_cells_and_the_gaps_between_them() {
    let grid = Grid::new(AREA, 4, 2, 8.0, 4.0);
    let span = grid.span(1, 0, 2, 2);
    assert_eq!(span.left(), grid.cell(1, 0).left());
    assert_eq!(span.right(), grid.cell(2, 0).right());
    assert_eq!(span.bottom(), grid.cell(1, 1).bottom());
}

#[test]
fn equal_columns_and_stacked_rows_follow_the_same_arithmetic() {
    let third = equal_columns(AREA, 4.0, 3, 2);
    assert!((third.right() - AREA.right()).abs() < 0.001);
    assert_eq!(third.height(), AREA.height());
    let row = stacked_row(AREA, 36.0, 2.0, 3);
    assert_eq!(row, Rect::new(10.0, 134.0, 200.0, 36.0));
}

#[test]
fn something_smaller_is_placed_at_the_start_the_middle_or_the_end() {
    let size = Size::new(20.0, 10.0);
    assert_eq!(
        place(size, AREA, Align::Start, Align::Start),
        Rect::new(10.0, 20.0, 20.0, 10.0)
    );
    assert_eq!(
        place(size, AREA, Align::Center, Align::Center),
        Rect::new(100.0, 65.0, 20.0, 10.0)
    );
    assert_eq!(
        place(size, AREA, Align::End, Align::End),
        Rect::new(190.0, 110.0, 20.0, 10.0)
    );
}

#[test]
fn values_snap_to_the_pixels_of_each_scale() {
    assert_eq!(snap(10.3, 1.0), 10.0);
    assert_eq!(snap(10.5, 1.0), 11.0);
    // At 150% a pixel is two thirds of a DIP.
    assert!((snap(10.4, 1.5) - 32.0 / 3.0).abs() < 1.0e-5);
    assert_eq!(snap(10.3, 2.0), 10.5);
    // A whole DIP is on a pixel at 100% and 200%, an even one at 150% too.
    for scale in [1.0, 1.5, 2.0] {
        assert_eq!(snap(12.0, scale), 12.0);
    }
}

#[test]
fn a_scale_that_makes_no_sense_leaves_values_alone() {
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(snap(10.3, scale), 10.3);
        assert_eq!(pixels(1.0, scale), 1.0);
    }
}

#[test]
fn snapped_neighbours_still_touch() {
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
        let [a, b, c] = row(
            Rect::new(0.3, 0.7, 100.1, 20.4),
            0.0,
            [Track::Flex(1.0), Track::Flex(1.0), Track::Flex(1.0)],
        );
        let (a, b, c) = (
            snap_rect(a, scale),
            snap_rect(b, scale),
            snap_rect(c, scale),
        );
        assert!((a.right() - b.left()).abs() < 1.0e-4, "{scale}");
        assert!((b.right() - c.left()).abs() < 1.0e-4, "{scale}");
        for rect in [a, b, c] {
            for side in [rect.left(), rect.top(), rect.right(), rect.bottom()] {
                let px = side * scale;
                assert!((px - px.round()).abs() < 1.0e-3, "{side} at {scale}");
            }
        }
    }
}

#[test]
fn a_hairline_is_one_pixel_at_every_scale() {
    assert_eq!(hairline(1.0), 1.0);
    assert_eq!(hairline(2.0), 0.5);
    assert!((hairline(1.5) * 1.5 - 1.0).abs() < 1.0e-6);
}
