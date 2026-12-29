//! The icon family as scenes for the dev renderer: a sheet of every icon
//! in both drawings at each size the family is made for, and the icons
//! that change shape, step by step.

use super::{Icon, Style, paint, paint_check, paint_play_pause, paint_struck};
use crate::dev::scenes::{Axes, Scale, Scene, Variant};
use crate::geometry::{Rect, Size};
use crate::render::{Canvas, Result};
use crate::theme::Color;
use crate::theme::icons::SIZES;
use crate::theme::sheet::{BACKGROUND, COLUMNS, GAP, SAMPLE, SAMPLE_FAINT};

/// One sheet for every size in [`SIZES`], in that order, and the changes.
pub const SCENES: &[Scene] = &[
    sheet_scene("icons-16", SIZES[0], sheet_16),
    sheet_scene("icons-20", SIZES[1], sheet_20),
    sheet_scene("icons-24", SIZES[2], sheet_24),
    sheet_scene("icons-32", SIZES[3], sheet_32),
    Scene::new("icons-motion", motion_size(), Axes::NONE, motion).at_scales(&Scale::UP_TO_300),
];

const fn sheet_scene(name: &'static str, side: f32, draw: crate::dev::scenes::DrawFn) -> Scene {
    Scene::new(name, sheet_size(side), Axes::NONE, draw).at_scales(&Scale::UP_TO_300)
}

/// The steps of a change that the motion scene shows.
const STEPS: [f32; 7] = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];
/// The sides the motion scene shows every change at: the smallest and the
/// largest the family is made for.
const MOTION_SIDES: [f32; 2] = [SIZES[0], SIZES[3]];

/// An icon that changes shape.
#[derive(Clone, Copy)]
enum Change {
    PlayPause(Style),
    /// The microphone being struck through, in a colour.
    Struck(Style, Color),
    Check,
}

/// The changes the motion scene shows, top to bottom, at every side.
const CHANGES: [Change; 6] = [
    Change::PlayPause(Style::Filled),
    Change::PlayPause(Style::Outline),
    Change::Struck(Style::Outline, SAMPLE),
    Change::Struck(Style::Filled, SAMPLE),
    Change::Check,
    // Shapes that overlap would show in a colour that lets the sheet
    // through.
    Change::Struck(Style::Filled, SAMPLE_FAINT),
];

/// The room one icon takes on a sheet: both drawings side by side.
const fn cell(side: f32) -> Size {
    Size::new(2.0 * side + GAP / 2.0, side)
}

const fn sheet_size(side: f32) -> Size {
    let cell = cell(side);
    let rows = Icon::ALL.len().div_ceil(COLUMNS);
    Size::new(
        GAP + COLUMNS as f32 * (cell.width + GAP),
        GAP + rows as f32 * (cell.height + GAP),
    )
}

/// Where each drawing of each icon is on the sheet for icons of `side`.
pub fn sheet(side: f32) -> impl Iterator<Item = (Icon, Style, Rect)> {
    let cell = cell(side);
    Icon::ALL
        .into_iter()
        .enumerate()
        .flat_map(move |(index, icon)| {
            let left = GAP + (index % COLUMNS) as f32 * (cell.width + GAP);
            let top = GAP + (index / COLUMNS) as f32 * (cell.height + GAP);
            [
                (icon, Style::Outline, Rect::new(left, top, side, side)),
                (
                    icon,
                    Style::Filled,
                    Rect::new(left + cell.width - side, top, side, side),
                ),
            ]
        })
}

fn draw_sheet(canvas: &Canvas<'_>, side: f32) -> Result<()> {
    canvas.clear(BACKGROUND);
    for (icon, style, rect) in sheet(side) {
        paint(canvas, icon, rect, SAMPLE, style)?;
    }
    Ok(())
}

fn sheet_16(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    draw_sheet(canvas, SIZES[0])
}

fn sheet_20(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    draw_sheet(canvas, SIZES[1])
}

fn sheet_24(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    draw_sheet(canvas, SIZES[2])
}

fn sheet_32(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    draw_sheet(canvas, SIZES[3])
}

const fn motion_size() -> Size {
    let widest = MOTION_SIDES[MOTION_SIDES.len() - 1];
    Size::new(
        GAP + STEPS.len() as f32 * (widest + GAP),
        GAP + (CHANGES.len() * MOTION_SIDES.len()) as f32 * (widest + GAP),
    )
}

/// Where step `step` of row `row` is in the motion scene, for an icon of
/// `side`.
fn motion_cell(row: usize, step: usize, side: f32) -> Rect {
    let widest = MOTION_SIDES[MOTION_SIDES.len() - 1];
    let inset = (widest - side) / 2.0;
    Rect::new(
        GAP + step as f32 * (widest + GAP) + inset,
        GAP + row as f32 * (widest + GAP) + inset,
        side,
        side,
    )
}

fn motion(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    canvas.clear(BACKGROUND);
    let rows = MOTION_SIDES
        .into_iter()
        .flat_map(|side| CHANGES.map(|change| (side, change)));
    for (row, (side, change)) in rows.enumerate() {
        for (step, progress) in STEPS.into_iter().enumerate() {
            let rect = motion_cell(row, step, side);
            match change {
                Change::PlayPause(style) => {
                    paint_play_pause(canvas, rect, SAMPLE, style, progress)?;
                }
                Change::Struck(style, colour) => {
                    paint_struck(canvas, Icon::MicrophoneOff, rect, colour, style, progress)?;
                }
                Change::Check => paint_check(canvas, rect, SAMPLE, progress)?,
            }
        }
    }
    Ok(())
}
