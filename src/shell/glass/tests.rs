use super::*;
use crate::theme::glass::{DARK_GLAZE, GLASS, GLASS_LIGHT};

fn open() -> ShellGeometry {
    ShellGeometry::open(0.0)
}

fn assert_in_order(stops: &[GradientStop]) {
    assert!(stops.iter().all(|stop| (0.0..=1.0).contains(&stop.offset)));
    assert!(
        stops
            .windows(2)
            .all(|pair| pair[0].offset <= pair[1].offset)
    );
}

#[test]
fn the_small_notch_is_never_glass() {
    assert_eq!(glass_height(&ShellGeometry::small(0.0)), 0.0);
    assert!(glass_height(&open()) > FADE);
}

#[test]
fn the_tint_starts_as_the_shell_of_the_small_notch() {
    for set in [GLASS, GLASS_LIGHT] {
        for height in [0.0, 1.0, 20.0, FADE, FADE + 4.0, glass_height(&open())] {
            let stops = tint(height, &set);
            assert_in_order(&stops);
            assert_eq!(stops[0].color, set.shell, "{height}");
        }
    }
}

#[test]
fn a_panel_on_its_way_out_turns_into_glass_as_it_goes() {
    let lowest = |height: f32| {
        tint(height, &GLASS)
            .iter()
            .map(|stop| stop.color.a)
            .fold(1.0, f32::min)
    };
    assert!(lowest(1.0) > 0.99);
    assert!(lowest(20.0) > lowest(40.0));
    assert!((lowest(FADE) - DARK_GLAZE.tint.a).abs() < 1e-3);
    // Never lighter than the tint the contrast was checked with.
    assert_eq!(lowest(glass_height(&open())), DARK_GLAZE.tint.a);
}

#[test]
fn the_grain_is_white_and_no_stronger_than_the_theme_says() {
    let grain = grain().unwrap();
    assert_eq!((grain.width(), grain.height()), (GRAIN_TILE, GRAIN_TILE));
    let most = (GRAIN * 255.0).round() as u8;
    let mut seen = [0_u32; 4];
    for pixel in grain.bytes().chunks_exact(4) {
        assert!(pixel.iter().all(|byte| *byte == pixel[0]));
        assert!(pixel[0] <= most);
        seen[usize::from(pixel[0])] += 1;
    }
    // Every shade about as often as the others.
    let even = GRAIN_TILE * GRAIN_TILE / 4;
    assert!(
        seen.iter().all(|count| count.abs_diff(even) < even / 5),
        "{seen:?}"
    );
}

#[cfg(feature = "dev")]
mod drawn {
    use super::*;
    use crate::dev::offscreen::{Offscreen, Pixel, Pixels as Image};
    use crate::geometry::Size;
    use crate::theme::palette::{DARK, LIGHT};

    const LEFT: f32 = 40.0;

    fn drawn(geometry: &ShellGeometry, set: &Palette, scale: f32) -> Image {
        let offscreen = Offscreen::new().unwrap();
        let size = Size::new(800.0, 224.0);
        let target = offscreen.target(size, scale).unwrap();
        let grain = grain().unwrap();
        target
            .draw(|canvas| match set.glass {
                true => paint_glass(canvas, geometry, set, &grain),
                false => paint(canvas, geometry, set),
            })
            .unwrap();
        target.pixels().unwrap()
    }

    #[test]
    fn the_bezel_part_is_opaque_black_and_the_rest_shows_what_is_behind() {
        for scale in [1.0, 1.5, 2.0] {
            let image = drawn(&ShellGeometry::open(LEFT), &GLASS, scale);
            let at = |x: f32, y: f32| image.get((x * scale) as u32, (y * scale) as u32).unwrap();
            for y in [0.0, 10.0, FUSE - 1.0] {
                assert_eq!(at(400.0, y), Pixel::BLACK, "{y} at {scale}");
            }
            let glass = at(400.0, FUSE + FADE + 10.0).a;
            let tinted = (DARK_GLAZE.tint.a * 255.0).round() as u8;
            assert!((tinted..=tinted + 4).contains(&glass), "{glass}");
            assert!(at(400.0, 206.0).a > glass, "the edge at {scale}");
        }
    }

    #[test]
    fn nothing_is_drawn_outside_the_solid_shell() {
        for height in [32.0, 60.0, 120.0, 208.0] {
            let geometry = ShellGeometry {
                height,
                ..ShellGeometry::open(LEFT)
            };
            let (solid, glass) = (drawn(&geometry, &DARK, 1.5), drawn(&geometry, &GLASS, 1.5));
            for y in 0..solid.height() {
                for x in 0..solid.width() {
                    if solid.get(x, y).unwrap().a == 0 {
                        assert_eq!(glass.get(x, y).unwrap().a, 0, "{x},{y} at {height}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_shell_as_high_as_the_notch_is_the_solid_one() {
        let small = ShellGeometry::small(LEFT);
        for (solid, glass) in [(DARK, GLASS), (LIGHT, GLASS_LIGHT)] {
            let (solid, glass) = (drawn(&small, &solid, 1.0), drawn(&small, &glass, 1.0));
            for y in 0..solid.height() {
                for x in 0..solid.width() {
                    assert_eq!(glass.get(x, y), solid.get(x, y), "{x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_light_shell_has_a_line_around_it_and_a_dark_one_has_none() {
        let small = ShellGeometry::small(LEFT);
        let (x, bottom) = ((LEFT + small.width / 2.0) as u32, small.height as u32 - 1);
        let light = drawn(&small, &LIGHT, 1.0);
        let (middle, edge) = (light.get(x, 10).unwrap(), light.get(x, bottom).unwrap());
        assert!(middle.r > 240 && middle.a == 255, "{middle:?}");
        assert!(edge.r < 215 && edge.a == 255, "{edge:?}");
        // The side facing the edge of the screen stays open.
        assert_eq!(light.get(x, 0), Some(middle));
        let dark = drawn(&small, &DARK, 1.0);
        assert_eq!(dark.get(x, bottom), Some(Pixel::BLACK));
    }
}
