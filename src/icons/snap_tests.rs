use super::*;

/// Stems of straight lines at these places.
fn lines(at: &[f32]) -> Vec<Stem> {
    at.iter().map(|&at| Stem { at, across: 0.0 }).collect()
}

/// A line width whose middle belongs at `phase`.
fn width(phase: f32) -> f32 {
    if phase == 0.0 { 2.0 } else { 1.0 }
}

/// The part of a pixel a position lies at.
fn part(position: f32) -> f32 {
    position - position.floor()
}

#[test]
fn the_phase_follows_the_nearest_whole_width() {
    for (width, expected) in [
        (0.4, 0.5),
        (1.0, 0.5),
        (1.25, 0.5),
        (1.5, 0.5),
        (1.5625, 0.5),
        (1.75, 0.0),
        (2.25, 0.0),
        (2.5, 0.0),
        (2.625, 0.0),
        (2.75, 0.5),
        (3.5, 0.5),
        (3.75, 0.0),
        (5.25, 0.5),
    ] {
        assert_eq!(phase(width), expected, "width {width}");
    }
}

#[test]
fn without_stems_the_grid_is_only_scaled() {
    let axis = Axis::new(&[], 10.0, 1.5, 1.0);
    assert_eq!(axis.place(0.0), 10.0);
    assert_eq!(axis.place(12.0), 28.0);
    assert_eq!(axis.place(24.0), 46.0);
}

#[test]
fn stems_land_on_the_phase() {
    // 16 pixels: two thirds of a pixel per unit.
    let unit = 16.0 / 24.0;
    for phase in [0.0, 0.5] {
        let stems = [3.0, 8.0, 12.0, 17.5, 21.0];
        let axis = Axis::new(&lines(&stems), 40.0, unit, width(phase));
        for stem in stems {
            assert_eq!(part(axis.place(stem)), phase, "stem {stem}, phase {phase}");
        }
    }
}

#[test]
fn a_pair_of_stems_is_centred_where_the_pixels_allow_it() {
    let unit = 16.0 / 24.0;
    // Twelve pixels apart on a lattice of whole pixels: exactly centred.
    let axis = Axis::new(&lines(&[3.0, 21.0]), 0.0, unit, 2.0);
    assert_eq!((axis.place(3.0), axis.place(21.0)), (2.0, 14.0));
    // On the lattice of pixel middles the same pair cannot be centred: it
    // goes half a pixel up or left, never down or right.
    let axis = Axis::new(&lines(&[3.0, 21.0]), 0.0, unit, 1.0);
    assert_eq!((axis.place(3.0), axis.place(21.0)), (1.5, 13.5));
    // A pair that is an odd number of pixels apart can.
    let axis = Axis::new(&lines(&[2.25, 21.75]), 0.0, unit, 1.0);
    assert_eq!((axis.place(2.25), axis.place(21.75)), (1.5, 14.5));
}

#[test]
fn equal_distances_stay_equal() {
    for side in [16.0, 20.0, 24.0, 32.0, 30.0, 48.0, 72.0, 96.0] {
        let unit = side / 24.0;
        for phase in [0.0, 0.5] {
            let stems = [4.0, 8.0, 12.0, 16.0, 20.0];
            let axis = Axis::new(&lines(&stems), 7.0, unit, width(phase));
            let placed = stems.map(|stem| axis.place(stem));
            let step = placed[1] - placed[0];
            assert!(step >= 1.0);
            for pair in placed.windows(2) {
                assert_eq!(pair[1] - pair[0], step, "side {side}, phase {phase}");
            }
        }
    }
}

#[test]
fn a_mirrored_drawing_stays_mirrored() {
    for side in [16.0, 20.0, 24.0, 32.0, 40.0, 60.0] {
        let unit = side / 24.0;
        for phase in [0.0, 0.5] {
            let stems = [3.0, 7.0, 10.5, 13.5, 17.0, 21.0];
            let axis = Axis::new(&lines(&stems), 0.0, unit, width(phase));
            let placed = stems.map(|stem| axis.place(stem));
            let centre = placed[0] + placed[5];
            assert_eq!(placed[1] + placed[4], centre, "side {side}, phase {phase}");
            assert_eq!(placed[2] + placed[3], centre, "side {side}, phase {phase}");
        }
    }
}

#[test]
fn snapping_moves_a_stem_a_pixel_at_most_at_the_sizes_in_use() {
    for side in [16.0, 20.0, 24.0, 32.0] {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            let unit = side * scale / 24.0;
            let line = crate::icons::stroke_width(side) * scale;
            let stems = [3.0, 9.0, 12.0, 15.0, 21.0];
            let axis = Axis::new(&lines(&stems), 0.0, unit, line);
            for stem in stems {
                let moved = (axis.place(stem) - stem * unit).abs();
                // A whole pixel only where the drawing cannot be both even
                // and in place: its inner distances are rounded first.
                assert!(
                    moved <= 1.0,
                    "side {side} at {scale}: stem {stem} moved {moved}"
                );
            }
        }
    }
}

#[test]
fn between_stems_positions_are_spread_evenly_and_outside_they_keep_their_scale() {
    let axis = Axis::new(&lines(&[6.0, 18.0]), 0.0, 1.0, 1.0);
    let (low, high) = (axis.place(6.0), axis.place(18.0));
    assert_eq!(axis.place(12.0), (low + high) / 2.0);
    assert_eq!(axis.place(9.0), low + (high - low) / 4.0);
    assert_eq!(axis.place(4.0), low - 2.0);
    assert_eq!(axis.place(20.0), high + 2.0);
}

#[test]
fn positions_never_swap_places() {
    for side in [12.0, 16.0, 20.0, 24.0, 32.0, 48.0] {
        let axis = Axis::new(
            &lines(&[2.0, 2.5, 3.0, 11.0, 11.7, 12.0, 22.0]),
            3.0,
            side / 24.0,
            1.0,
        );
        let mut before = axis.place(0.0);
        for tenth in 1..=240 {
            let here = axis.place(tenth as f32 / 10.0);
            assert!(here >= before, "side {side}: {tenth} tenths");
            before = here;
        }
    }
}

#[test]
fn a_blend_goes_from_one_axis_to_the_other() {
    let from = Axis::new(&lines(&[8.0]), 0.0, 1.0, 1.0);
    let to = Axis::new(&lines(&[6.0, 10.0]), 0.0, 1.0, 2.0);
    for grid in [0.0, 6.0, 8.0, 9.5, 24.0] {
        assert_eq!(from.blend(&to, 0.0).place(grid), from.place(grid));
        assert_eq!(from.blend(&to, 1.0).place(grid), to.place(grid));
        let half = from.blend(&to, 0.5).place(grid);
        assert_eq!(half, (from.place(grid) + to.place(grid)) / 2.0);
    }
}

#[test]
fn a_dot_lands_where_its_whole_width_is_sharp() {
    // At 16 pixels a line is 1.25 wide and belongs in the middle of a
    // pixel. A dot one unit across comes to two pixels with its line, and
    // belongs on the border between two.
    let unit = 16.0 / 24.0;
    let dot = Stem {
        at: 12.0,
        across: 1.0,
    };
    let stems = [lines(&[4.0]), vec![dot], lines(&[20.0])].concat();
    let axis = Axis::new(&stems, 0.0, unit, 1.25);
    assert_eq!(part(axis.place(4.0)), 0.5);
    assert_eq!(part(axis.place(12.0)), 0.0);
    assert_eq!(part(axis.place(20.0)), 0.5);
    // Three of them in a row stay equally far apart.
    let row: Vec<Stem> = [5.0, 12.0, 19.0]
        .map(|at| Stem { at, across: 1.0 })
        .to_vec();
    let axis = Axis::new(&row, 0.0, unit, 1.25);
    let placed = [5.0, 12.0, 19.0].map(|at| axis.place(at));
    assert_eq!(placed[1] - placed[0], placed[2] - placed[1]);
    assert!(placed.iter().all(|at| part(*at) == 0.0));
}

#[test]
fn positions_never_swap_places_around_a_dot() {
    for side in [12.0, 16.0, 20.0, 24.0, 32.0, 48.0] {
        for across in [0.5, 1.0, 1.75] {
            let mut stems = lines(&[3.0, 11.6, 12.4, 21.0]);
            stems.insert(2, Stem { at: 12.0, across });
            let axis = Axis::new(&stems, 0.0, side / 24.0, crate::icons::stroke_width(side));
            let mut before = axis.place(0.0);
            for tenth in 1..=240 {
                let here = axis.place(tenth as f32 / 10.0);
                assert!(here >= before, "side {side}, dot {across}: {tenth} tenths");
                before = here;
            }
        }
    }
}
