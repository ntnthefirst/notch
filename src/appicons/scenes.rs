//! App tiles as a scene for the dev renderer: every mark and a few icons
//! of Windows itself, on tiles of every size.
//!
//! The icons come from the shell of the PC the scene is drawn on, so this
//! sheet is the one scene that differs a little between Windows versions.
//! What a PC does not have shows as the icon for any app.

use std::env;
use std::path::PathBuf;
use std::thread;

use windows::core::Result;

use super::cache::Found;
use super::system::{Fetch, Source, Wanted, prepare};
use super::{AppIdentity, Tile, glyph, icon_pixels, paint};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::{Point, Size, Step};
use crate::platform::app_icon::ShellIcons;
use crate::render::{Canvas, Painter};
use crate::theme::appicons::{BADGE_SIDE, LAUNCH_SIDE, ROW_SIDE};
use crate::theme::color::SHELL;
use crate::theme::sheet::{APP_TILE_LARGE, GAP};

pub const SCENES: &[Scene] = &[Scene::new(
    "appicons-sheet",
    Size::new(WIDTH, HEIGHT),
    Axes::NONE,
    sheet,
)];

/// One row per size of tile, the largest last. That one is no size of the
/// panel: it is there to compare the weight and the centring of what is
/// on the tiles.
const SIDES: [f32; 4] = [BADGE_SIDE, ROW_SIDE, LAUNCH_SIDE, APP_TILE_LARGE];

/// The apps on a row whose icon comes from Windows.
const APPS: usize = 9;
/// The tiles of a row: the icon for any app, every mark, then the apps.
/// Every row starts at the left; the widest one sets the width of the
/// sheet.
const COLUMNS: usize = 1 + glyph::ALL.len() + APPS;
const WIDTH: f32 = GAP + COLUMNS as f32 * (APP_TILE_LARGE + GAP);
const HEIGHT: f32 = BADGE_SIDE + ROW_SIDE + LAUNCH_SIDE + APP_TILE_LARGE + 5.0 * GAP;

/// An app whose mark is not shipped, when it is installed, and programs,
/// apps and a shortcut that come with Windows.
fn apps() -> [AppIdentity; APPS] {
    let windows = env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_default();
    let roaming = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let path = |folder: &PathBuf, file: &str| folder.join(file).to_string_lossy().into_owned();
    let program = |file: &str| AppIdentity::Program(path(&windows, file));
    [
        AppIdentity::AppId("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".to_owned()),
        program("explorer.exe"),
        program("regedit.exe"),
        program(r"System32\notepad.exe"),
        program(r"System32\cmd.exe"),
        program(r"System32\Taskmgr.exe"),
        AppIdentity::AppId("Microsoft.Windows.Explorer".to_owned()),
        AppIdentity::Family("Microsoft.WindowsCalculator_8wekyb3d8bbwe".to_owned()),
        AppIdentity::Shortcut(path(
            &roaming,
            r"Microsoft\Windows\Start Menu\Programs\File Explorer.lnk",
        )),
    ]
}

/// The tile of an app without a mark, waiting for its icon. The panel
/// never waits; a sheet has nothing to draw again later.
fn tile(shell: &mut ShellIcons, app: &AppIdentity, side: f32, scale: f32) -> Tile {
    let found = Source::of(app).map(|source| {
        let wanted = Wanted {
            source,
            side: icon_pixels(side, scale),
        };
        prepare(shell.fetch(&wanted))
    });
    match found {
        Some(Found::Icon(picture)) => Tile::Icon(picture),
        Some(Found::Nothing) | None => Tile::Generic,
    }
}

/// Every tile of the sheet, row by row.
fn tiles(scale: f32) -> Vec<Vec<Tile>> {
    let apps = apps();
    let all = || {
        let mut shell = ShellIcons::new();
        let row = |side: f32, shell: &mut ShellIcons| -> Vec<Tile> {
            let marks = glyph::ALL.iter().map(|mark| Tile::Brand(mark));
            let mut row: Vec<Tile> = [Tile::Generic].into_iter().chain(marks).collect();
            row.extend(apps.iter().map(|app| tile(shell, app, side, scale)));
            row
        };
        SIDES.iter().map(|side| row(*side, &mut shell)).collect()
    };
    // The shell is asked on a thread of its own, as the panel does it. The
    // thread that draws scenes takes part in COM in another way.
    thread::scope(|scope| scope.spawn(all).join()).unwrap_or_default()
}

fn sheet(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let corners = [
        Step::Line(Point::new(WIDTH, 0.0)),
        Step::Line(Point::new(WIDTH, HEIGHT)),
        Step::Line(Point::new(0.0, HEIGHT)),
    ];
    canvas.fill_path(Point::new(0.0, 0.0), &corners, SHELL)?;
    let scale = variant.scale.factor();
    let painter = Painter::new(canvas)?;
    let mut top = GAP;
    for (side, row) in SIDES.iter().zip(tiles(scale)) {
        let mut left = GAP;
        for tile in &row {
            paint(&painter, tile, Point::new(left, top), *side)?;
            left += side + GAP;
        }
        top += side + GAP;
    }
    Ok(())
}
