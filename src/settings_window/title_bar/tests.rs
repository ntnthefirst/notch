use super::*;
use crate::theme::palette::{DARK, LIGHT};

const SIZE: Size = Size::new(880.0, 640.0);
const SCALES: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 3.0];

/// What lies at a point in DIPs of a window at `scale`.
fn at(x: f32, y: f32, scale: f32, maximized: bool) -> Part {
    let pixel = |dips: f32| (dips * scale).floor() as i32;
    let size = PxSize::new(pixel(SIZE.width), pixel(SIZE.height));
    part(PxPoint::new(pixel(x), pixel(y)), size, scale, maximized)
}

#[test]
fn the_buttons_lie_where_windows_has_them() {
    for scale in SCALES {
        for maximized in [false, true] {
            for (x, wanted) in [
                (880.0 - 115.0, Part::Minimize),
                (880.0 - 69.0, Part::Maximize),
                (880.0 - 23.0, Part::Close),
                (880.0 - 145.0, Part::Caption),
            ] {
                assert_eq!(at(x, 16.0, scale, maximized), wanted, "{x} at {scale}");
            }
            assert_eq!(at(860.0, 31.0, scale, maximized), Part::Close);
            assert_eq!(at(860.0, 33.0, scale, maximized), Part::Inside);
        }
    }
}

#[test]
fn what_is_hit_is_what_was_drawn() {
    // At each scale the drawing snaps to pixels: the hit goes with it.
    for scale in SCALES {
        let [minimize, maximize, close] = buttons(SIZE.width, scale);
        assert_eq!(minimize.right(), maximize.left());
        assert_eq!(maximize.right(), close.left());
        assert_eq!(close.right(), SIZE.width);
        let edge = (maximize.left() * scale).round() as i32;
        let size = PxSize::new((880.0 * scale) as i32, (640.0 * scale) as i32);
        let hit = |x| part(PxPoint::new(x, (20.0 * scale) as i32), size, scale, false);
        assert_eq!(hit(edge - 1), Part::Minimize, "{scale}");
        assert_eq!(hit(edge), Part::Maximize, "{scale}");
    }
}

#[test]
fn the_top_edge_and_its_corners_resize() {
    for scale in SCALES {
        assert_eq!(at(1.0, 1.0, scale, false), Part::TopLeft);
        assert_eq!(at(440.0, 1.0, scale, false), Part::Top);
        assert_eq!(at(879.0, 1.0, scale, false), Part::TopRight);
        assert_eq!(at(440.0, 9.0, scale, false), Part::Caption);
        // Over the buttons there is less of it.
        assert_eq!(at(800.0, 1.0, scale, false), Part::Top);
        assert_eq!(at(811.0, 5.0, scale, false), Part::Maximize);
    }
}

#[test]
fn maximised_the_corner_of_the_screen_closes() {
    for scale in SCALES {
        assert_eq!(at(879.5, 0.0, scale, true), Part::Close);
        assert_eq!(at(440.0, 0.0, scale, true), Part::Caption);
        assert_eq!(at(0.0, 0.0, scale, true), Part::Caption);
    }
}

#[test]
fn outside_and_below_is_left_to_the_window() {
    assert_eq!(at(-4.0, 10.0, 1.0, false), Part::Inside);
    assert_eq!(at(884.0, 10.0, 1.0, false), Part::Inside);
    assert_eq!(at(440.0, 300.0, 1.0, false), Part::Inside);
}

#[test]
fn each_button_asks_for_its_own() {
    assert_eq!(
        pressed(MINIMIZE),
        Some(SettingsEffect::Window(WindowAct::Minimize))
    );
    assert_eq!(
        pressed(MAXIMIZE),
        Some(SettingsEffect::Window(WindowAct::Maximize))
    );
    assert_eq!(pressed(CLOSING), Some(SettingsEffect::Close));
    assert_eq!(pressed(NAME), None);
}

#[test]
fn a_button_shows_how_it_is_used() {
    let usual = Stance::default();
    let hover = Levels {
        hover: 1.0,
        ..Levels::default()
    };
    for palette in [DARK, LIGHT] {
        let rest = coat(&palette, true, usual, &Levels::default());
        assert_eq!((rest.fill.a, rest.ink), (0.0, palette.text));
        let red = coat(&palette, true, usual, &hover);
        assert_eq!((red.fill, red.ink), (CLOSE, ON_CLOSE));
        let other = coat(&palette, false, usual, &hover);
        assert_eq!((other.fill, other.ink), (palette.fill_hover, palette.text));
        // Dimmed while another window is in use, and not under the pointer.
        let away = Stance {
            active: false,
            ..usual
        };
        let dim = coat(&palette, false, away, &Levels::default());
        assert_eq!(dim.ink, palette.text_disabled);
        assert_eq!(coat(&palette, false, away, &hover).ink, palette.text);
    }
}
