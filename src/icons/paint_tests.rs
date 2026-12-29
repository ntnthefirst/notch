//! Icons on a canvas: every one of them draws, at every size and scale.

use super::scenes;
use super::{Icon, Style, paint, paint_check, paint_play_pause, paint_struck};
use crate::dev::offscreen::{Offscreen, Pixels};
use crate::geometry::{Rect, Size};
use crate::render::{Canvas, Result};
use crate::theme::Color;
use crate::theme::icons::SIZES;

const SCALES: [f32; 6] = [1.0, 1.25, 1.5, 1.75, 2.0, 3.0];
const WHITE: Color = Color::rgb(255, 255, 255);

/// Draws one icon alone on a transparent image with `room` DIPs around it.
fn alone(
    offscreen: &Offscreen,
    icon: Icon,
    style: Style,
    side: f32,
    scale: f32,
    colour: Color,
) -> Pixels {
    let room = 4.0;
    let size = Size::new(side + 2.0 * room, side + 2.0 * room);
    let target = offscreen.target(size, scale).unwrap();
    target
        .draw(|canvas| {
            paint(
                canvas,
                icon,
                Rect::new(room, room, side, side),
                colour,
                style,
            )
        })
        .unwrap();
    target.pixels().unwrap()
}

/// The highest opacity in the image and how many pixels have any.
fn ink(pixels: &Pixels) -> (u8, usize) {
    let mut most = 0;
    let mut count = 0;
    for y in 0..pixels.height() {
        for x in 0..pixels.width() {
            let alpha = pixels.get(x, y).unwrap().a;
            most = most.max(alpha);
            count += usize::from(alpha > 0);
        }
    }
    (most, count)
}

#[test]
fn every_icon_draws_at_every_size_and_scale() {
    let offscreen = Offscreen::new().unwrap();
    for icon in Icon::ALL {
        for style in Style::ALL {
            for side in SIZES {
                for scale in SCALES {
                    let pixels = alone(&offscreen, icon, style, side, scale, WHITE);
                    let (most, count) = ink(&pixels);
                    let label = format!("{} {style:?} at {side} x {scale}", icon.name());
                    // Small dots sit on the corner where four pixels meet
                    // and cover each for about three quarters.
                    assert!(most > 160, "{label} is faint: {most}");
                    assert!(count > 8, "{label} has almost no ink");
                }
            }
        }
    }
}

#[test]
fn an_icon_stays_inside_its_square() {
    let offscreen = Offscreen::new().unwrap();
    for icon in Icon::ALL {
        for style in Style::ALL {
            for (side, scale) in [(16.0, 1.0), (20.0, 1.25), (24.0, 1.5), (32.0, 3.0)] {
                let pixels = alone(&offscreen, icon, style, side, scale, WHITE);
                // The square starts four DIPs in; a pixel of slack covers
                // the soft edge of a line that ends on its border.
                let first = (4.0 * scale) as u32 - 1;
                let last = ((4.0 + side) * scale).ceil() as u32;
                for y in 0..pixels.height() {
                    for x in 0..pixels.width() {
                        let inside = (first..=last).contains(&x) && (first..=last).contains(&y);
                        assert!(
                            inside || pixels.get(x, y).unwrap().a == 0,
                            "{} {style:?} at {side} x {scale} draws at {x},{y}",
                            icon.name()
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_colour_that_lets_through_is_laid_down_once() {
    let offscreen = Offscreen::new().unwrap();
    let faint = Color { a: 0.5, ..WHITE };
    for icon in Icon::ALL {
        for style in Style::ALL {
            let pixels = alone(&offscreen, icon, style, 24.0, 2.0, faint);
            let (most, _) = ink(&pixels);
            // Half of 255, with a little room for rounding.
            assert!(
                (120..=132).contains(&most),
                "{} {style:?}: overlapping shapes add up to {most}",
                icon.name()
            );
        }
    }
}

#[test]
fn every_cell_of_every_sheet_has_ink() {
    let offscreen = Offscreen::new().unwrap();
    let sheets = scenes::SCENES
        .iter()
        .filter(|scene| scene.name != "icons-motion");
    for (scene, side) in sheets.zip(SIZES) {
        for variant in scene.variants() {
            let scale = variant.scale.factor();
            let image = scene
                .render(
                    &offscreen,
                    &variant,
                    crate::dev::scenes::Backdrop::Transparent,
                )
                .unwrap()
                .pixels()
                .unwrap();
            let background = image.get(0, 0).unwrap();
            let mut cells = 0;
            for (icon, style, rect) in scenes::sheet(side) {
                let (left, top) = (
                    (rect.origin.x * scale) as u32,
                    (rect.origin.y * scale) as u32,
                );
                let across = (side * scale) as u32;
                let inked = (top..top + across)
                    .flat_map(|y| (left..left + across).map(move |x| (x, y)))
                    .filter(|&(x, y)| image.get(x, y).unwrap() != background)
                    .count();
                assert!(
                    inked > 8,
                    "{}: {} {style:?} left its cell empty",
                    scene.file_name(&variant),
                    icon.name()
                );
                cells += 1;
            }
            assert_eq!(cells, 2 * Icon::ALL.len());
        }
    }
}

#[test]
fn a_straight_line_is_sharp_at_every_size_and_scale() {
    // The plus is two straight lines through the middle. Sharp means that
    // a cut across a line finds a pixel that is all but fully covered, no
    // more pixels than the line is wide plus a soft one on each side, and
    // the same softness on both sides.
    let offscreen = Offscreen::new().unwrap();
    for side in SIZES {
        for scale in SCALES {
            let pixels = alone(&offscreen, Icon::Add, Style::Outline, side, scale, WHITE);
            let label = format!("{side} x {scale}");
            // A row a quarter down the square crosses only the upright.
            let row = ((4.0 + side * 0.3) * scale) as u32;
            let cut: Vec<u8> = (0..pixels.width())
                .map(|x| pixels.get(x, row).unwrap().a)
                .filter(|alpha| *alpha > 0)
                .collect();
            let width = super::stroke_width(side) * scale;
            let most = cut.iter().copied().max().unwrap_or(0);
            assert!(most >= 212, "{label}: {cut:?}");
            assert!(cut.len() as f32 <= width.floor() + 2.0, "{label}: {cut:?}");
            let (first, last) = (cut[0], cut[cut.len() - 1]);
            // One of the eight samples Direct2D takes across a pixel may fall
            // on either side of an edge.
            assert!(first.abs_diff(last) <= 40, "{label}: {cut:?}");
        }
    }
}

/// What `draw` puts in a square of `side` DIPs at 150%.
fn painted(
    offscreen: &Offscreen,
    side: f32,
    draw: impl FnOnce(&Canvas<'_>, Rect) -> Result<()>,
) -> Pixels {
    let target = offscreen
        .target(Size::new(side + 8.0, side + 8.0), 1.5)
        .unwrap();
    target
        .draw(|canvas| draw(canvas, Rect::new(4.0, 4.0, side, side)))
        .unwrap();
    target.pixels().unwrap()
}

/// The largest difference in opacity between two images of one size.
fn apart(one: &Pixels, other: &Pixels) -> u8 {
    assert_eq!((one.width(), one.height()), (other.width(), other.height()));
    let mut most = 0;
    for y in 0..one.height() {
        for x in 0..one.width() {
            let (a, b) = (one.get(x, y).unwrap().a, other.get(x, y).unwrap().a);
            most = most.max(a.abs_diff(b));
        }
    }
    most
}

/// What the eye does not see between two ways of drawing the same shape.
/// Where two round line ends meet on a straight line, Direct2D leaves a
/// pixel or two a sixteenth off the line drawn in one go.
const SAME: u8 = 20;

#[test]
fn play_and_pause_change_into_each_other_without_a_jump() {
    let offscreen = Offscreen::new().unwrap();
    for style in Style::ALL {
        for side in SIZES {
            let at = |progress: f32| {
                painted(&offscreen, side, |canvas, rect| {
                    paint_play_pause(canvas, rect, WHITE, style, progress)
                })
            };
            let icon = |icon: Icon| {
                painted(&offscreen, side, |canvas, rect| {
                    paint(canvas, icon, rect, WHITE, style)
                })
            };
            let label = format!("{style:?} at {side}");
            let (play, pause) = (
                apart(&at(0.0), &icon(Icon::Play)),
                apart(&at(1.0), &icon(Icon::Pause)),
            );
            assert!(play <= SAME, "{label}: off play by {play}");
            assert!(pause <= SAME, "{label}: off pause by {pause}");
            // In between it is neither, and it never disappears.
            let halfway = at(0.5);
            assert!(apart(&halfway, &icon(Icon::Play)) > SAME, "{label}");
            assert!(apart(&halfway, &icon(Icon::Pause)) > SAME, "{label}");
            assert!(ink(&halfway).1 > 8, "{label}");
        }
    }
}

#[test]
fn a_slash_draws_on_from_the_icon_without_one() {
    let offscreen = Offscreen::new().unwrap();
    for style in Style::ALL {
        for side in SIZES {
            let at = |progress: f32| {
                painted(&offscreen, side, |canvas, rect| {
                    paint_struck(canvas, Icon::MicrophoneOff, rect, WHITE, style, progress)
                })
            };
            let icon = |icon: Icon| {
                painted(&offscreen, side, |canvas, rect| {
                    paint(canvas, icon, rect, WHITE, style)
                })
            };
            let label = format!("{style:?} at {side}");
            assert_eq!(apart(&at(0.0), &icon(Icon::Microphone)), 0, "{label}");
            assert_eq!(apart(&at(1.0), &icon(Icon::MicrophoneOff)), 0, "{label}");
            assert!(apart(&at(0.5), &at(0.0)) > SAME, "{label}");
            assert!(apart(&at(0.5), &at(1.0)) > SAME, "{label}");
        }
    }
}

#[test]
fn a_check_draws_itself_from_nothing() {
    let offscreen = Offscreen::new().unwrap();
    for side in SIZES {
        let at = |progress: f32| {
            painted(&offscreen, side, |canvas, rect| {
                paint_check(canvas, rect, WHITE, progress)
            })
        };
        assert_eq!(ink(&at(0.0)).1, 0, "side {side}");
        let whole = painted(&offscreen, side, |canvas, rect| {
            paint(canvas, Icon::Check, rect, WHITE, Style::Outline)
        });
        assert!(apart(&at(1.0), &whole) <= SAME, "side {side}");
        let mut before = 0;
        for step in 1..=10 {
            let inked = ink(&at(step as f32 / 10.0)).1;
            assert!(inked > before, "side {side}, step {step}");
            before = inked;
        }
    }
}
