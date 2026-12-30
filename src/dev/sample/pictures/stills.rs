//! A room as a camera would show it, and the small pictures of files and
//! of what was copied: a page of text, a chart, a window.

use std::array;

use super::paint::{Rng, mix, paint, slab, smooth};
use crate::platform::bitmap::Pixels;
use crate::theme::sample::{PAPER, ROOM};

/// The seed of the room. There is only one.
const ROOM_SEED: u64 = 0xCA11;

/// The head and the shoulders of whoever sits in front of the camera, as
/// parts of the height of the picture.
const HEAD: (f32, f32) = (0.13, 0.17);
const HEAD_HEIGHT: f32 = 0.44;
const SHOULDERS: (f32, f32) = (0.40, 0.30);
const SHOULDERS_HEIGHT: f32 = 1.02;
/// The picture frame on the wall behind them.
const FRAME: (f32, f32) = (0.17, 0.12);

/// The sheet of a page: half its width and height, and the white around
/// its text.
const SHEET: (f32, f32) = (0.33, 0.44);
const SHEET_MARGIN: f32 = 0.07;
/// The lines of text on a page: how many, where the first lies, how far
/// they are apart and how thick they are.
const LINES: usize = 9;
const FIRST_LINE: f32 = 0.30;
const LINE_STEP: f32 = 0.068;
const LINE_HALF: f32 = 0.013;
const HEADING_HEIGHT: f32 = 0.17;
const HEADING_HALF: f32 = 0.028;

/// The bars of a chart, the line they stand on and the room around them.
const BARS: usize = 6;
const CHART_FLOOR: f32 = 0.84;
const CHART_MARGIN: f32 = 0.12;
/// How much of its column a bar fills.
const BAR_FILL: f32 = 0.62;

/// The title bar and the side bar of a window, and the cards in it.
const TITLE_BAR: f32 = 0.12;
const SIDE_BAR: f32 = 0.26;
const CARDS: usize = 3;
const CARD_HALF: f32 = 0.11;

/// A rounded bar from `left`, `width` wide, around the height `centre`.
fn bar(point: (f32, f32), left: f32, centre: f32, width: f32, half: f32) -> f32 {
    let middle = (left + width / 2.0, centre);
    slab(point, middle, (width / 2.0, half), half.min(width / 2.0))
}

/// Somebody at a desk in a quiet room, as a webcam shows it: a head and
/// shoulders without a face.
pub fn camera(width: u32, height: u32) -> Option<Pixels> {
    let [shade, wall, light, warm] = ROOM;
    let across = width as f32 / height as f32;
    let middle = across / 2.0;
    paint(width, height, ROOM_SEED, |(x, y)| {
        // Daylight comes in from the left and fades along the wall.
        let lit = (1.0 - smooth(0.0, across, x)) * (1.0 - 0.4 * y);
        let room = mix(shade, wall, 0.25 + 0.75 * lit);
        let frame = slab((x, y), (across * 0.82, 0.30), FRAME, 0.015);
        let room = mix(room, light, 0.3 * frame);
        let shoulders = slab((x, y), (middle, SHOULDERS_HEIGHT), SHOULDERS, 0.2);
        let body = mix(room, shade, shoulders);
        let head = slab((x, y), (middle, HEAD_HEIGHT), HEAD, HEAD.0);
        mix(body, warm, head)
    })
}

/// A page of text on a desk: a heading and lines of different lengths.
pub fn page(seed: u64, width: u32, height: u32) -> Option<Pixels> {
    let [ink, desk, paper, accent] = PAPER;
    let across = width as f32 / height as f32;
    let mut rng = Rng::new(seed);
    let heading = rng.between(0.4, 0.75);
    let lines: [f32; LINES] = array::from_fn(|_| rng.between(0.45, 1.0));
    let sheet = (SHEET.0.min(across * 0.42), SHEET.1);
    let left = across / 2.0 - sheet.0 + SHEET_MARGIN;
    let room = 2.0 * (sheet.0 - SHEET_MARGIN);
    paint(width, height, seed, |point| {
        let on_sheet = slab(point, (across / 2.0, 0.5), sheet, 0.02);
        let mut colour = mix(desk, paper, on_sheet);
        let title = bar(point, left, HEADING_HEIGHT, heading * room, HEADING_HALF);
        colour = mix(colour, accent, title);
        for (row, part) in lines.iter().enumerate() {
            let at = FIRST_LINE + row as f32 * LINE_STEP;
            let line = bar(point, left, at, part * room, LINE_HALF);
            colour = mix(colour, mix(paper, ink, 0.45), line);
        }
        colour
    })
}

/// A chart with bars, as it is copied out of a spreadsheet.
pub fn chart(seed: u64, width: u32, height: u32) -> Option<Pixels> {
    let [ink, _, paper, accent] = PAPER;
    let across = width as f32 / height as f32;
    let mut rng = Rng::new(seed);
    let heights: [f32; BARS] = array::from_fn(|_| rng.between(0.2, 0.62));
    let column = (across - 2.0 * CHART_MARGIN) / BARS as f32;
    paint(width, height, seed, |point| {
        let floor = bar(
            point,
            CHART_MARGIN,
            CHART_FLOOR,
            across - 2.0 * CHART_MARGIN,
            0.006,
        );
        let mut colour = mix(paper, mix(paper, ink, 0.5), floor);
        for (index, tall) in heights.iter().enumerate() {
            let left = CHART_MARGIN + column * (index as f32 + (1.0 - BAR_FILL) / 2.0);
            let middle = (left + column * BAR_FILL / 2.0, CHART_FLOOR - tall / 2.0);
            let shape = slab(point, middle, (column * BAR_FILL / 2.0, tall / 2.0), 0.02);
            // The last bar is the one the chart is about.
            let fill = if index + 1 == BARS {
                accent
            } else {
                mix(paper, ink, 0.3)
            };
            colour = mix(colour, fill, shape);
        }
        colour
    })
}

/// A window of some app, as a screenshot shows it: a title bar, a side
/// bar and a few cards.
pub fn window(seed: u64, width: u32, height: u32) -> Option<Pixels> {
    let [ink, grey, paper, accent] = PAPER;
    let across = width as f32 / height as f32;
    let mut rng = Rng::new(seed);
    let cards: [f32; CARDS] = array::from_fn(|_| rng.between(0.5, 1.0));
    let side = across * SIDE_BAR;
    let room = across - side - 0.16;
    let step = (1.0 - TITLE_BAR) / CARDS as f32;
    paint(width, height, seed, |(x, y)| {
        let mut colour = mix(
            paper,
            mix(paper, grey, 0.45),
            1.0 - smooth(side, side + 0.01, x),
        );
        for (index, part) in cards.iter().enumerate() {
            let at = TITLE_BAR + step * (index as f32 + 0.5);
            let card = bar((x, y), side + 0.08, at, room * part, CARD_HALF);
            let fill = if index == 0 {
                accent
            } else {
                mix(paper, grey, 0.3)
            };
            colour = mix(colour, fill, card);
            let entry = bar((x, y), 0.06, at, side - 0.12, 0.02);
            colour = mix(colour, mix(grey, ink, 0.3), entry);
        }
        mix(ink, colour, smooth(TITLE_BAR - 0.005, TITLE_BAR + 0.005, y))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stills_have_the_asked_size() {
        let stills = [
            camera(48, 27),
            page(1, 32, 32),
            chart(1, 40, 25),
            window(1, 40, 25),
        ];
        let sizes: Vec<(u32, u32)> = stills
            .iter()
            .map(|still| {
                let still = still.as_ref().unwrap();
                (still.width(), still.height())
            })
            .collect();
        assert_eq!(sizes, [(48, 27), (32, 32), (40, 25), (40, 25)]);
    }

    #[test]
    fn another_seed_gives_another_picture() {
        assert_ne!(page(1, 32, 32), page(2, 32, 32));
        assert_ne!(chart(1, 32, 20), chart(2, 32, 20));
        assert_ne!(window(1, 32, 20), window(2, 32, 20));
        assert_eq!(page(3, 32, 32), page(3, 32, 32));
    }
}
