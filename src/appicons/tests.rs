//! What a tile shows, with icons that come from the test itself.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::fake::FakeIcons;
use super::gray::Picture;
use super::system::Fetch;
use super::*;

/// Longest wait for the worker before a test gives up.
const PATIENCE: Duration = Duration::from_secs(20);

/// Gives a white square for everything and counts how often it is asked.
struct White(Arc<AtomicUsize>);

impl Fetch for White {
    fn fetch(&mut self, wanted: &Wanted) -> Option<Picture> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let pixels = (wanted.side * wanted.side) as usize;
        Picture::new(
            wanted.side,
            wanted.side,
            [255, 255, 255, 255].repeat(pixels),
        )
    }
}

struct Harness {
    icons: AppIcons,
    asked: Arc<AtomicUsize>,
    ready: Receiver<()>,
}

fn harness() -> Harness {
    let asked = Arc::new(AtomicUsize::new(0));
    let (tell, ready) = mpsc::channel();
    let make = {
        let asked = Arc::clone(&asked);
        move || Box::new(White(Arc::clone(&asked))) as Box<dyn Fetch>
    };
    let icons = AppIcons::new(Arc::new(make), move || {
        let _ = tell.send(());
    });
    Harness {
        icons,
        asked,
        ready,
    }
}

impl Harness {
    fn wait(&self) {
        self.ready.recv_timeout(PATIENCE).unwrap();
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

fn program(path: &str) -> AppIdentity {
    AppIdentity::Program(path.to_owned())
}

#[test]
fn an_app_with_a_mark_shows_it_without_asking_windows() {
    let mut h = harness();
    let apps = [
        program("GitHubDesktop.exe"),
        program(r"C:\Apps\GitHubDesktop\GitHubDesktop.exe"),
        AppIdentity::AppId("com.squirrel.GitHubDesktop.GitHubDesktop".to_owned()),
    ];
    for app in &apps {
        for side in [tokens::BADGE_SIDE, tokens::ROW_SIDE, tokens::LAUNCH_SIDE] {
            let tile = h.icons.resolve(app, side, 1.5);
            assert!(
                matches!(tile, Tile::Brand(mark) if mark.name == "github"),
                "{app:?}"
            );
        }
    }
    assert_eq!(h.asked(), 0);
    assert_eq!(h.icons.kept(), (0, 0));
}

#[test]
fn an_app_whose_mark_is_not_shipped_shows_its_own_icon() {
    let mut h = harness();
    let app = AppIdentity::AppId("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".to_owned());
    let side = tokens::BADGE_SIDE;
    assert_eq!(h.icons.resolve(&app, side, 1.0), Tile::Generic);
    h.wait();
    let Tile::Icon(picture) = h.icons.resolve(&app, side, 1.0) else {
        panic!("the icon is there after the worker said so");
    };
    assert_eq!(picture.width(), icon_pixels(side, 1.0));
    assert_eq!(h.asked(), 1);
}

#[test]
fn any_other_app_is_generic_until_its_icon_is_there() {
    let mut h = harness();
    let app = program(r"C:\Windows\explorer.exe");
    assert_eq!(h.icons.resolve(&app, 32.0, 2.0), Tile::Generic);
    assert_eq!(h.icons.resolve(&app, 32.0, 2.0), Tile::Generic);
    h.wait();
    let Tile::Icon(picture) = h.icons.resolve(&app, 32.0, 2.0) else {
        panic!("the icon is there after the worker said so");
    };
    let pixels = icon_pixels(32.0, 2.0);
    assert_eq!((picture.width(), picture.height()), (pixels, pixels));
    assert_eq!(h.asked(), 1);
}

#[test]
fn the_icon_is_asked_for_in_the_pixels_of_the_display() {
    let mut h = harness();
    let app = program(r"C:\Windows\explorer.exe");
    for scale in [1.0, 1.5, 2.0] {
        h.icons.resolve(&app, 20.0, scale);
        h.wait();
        let Tile::Icon(picture) = h.icons.resolve(&app, 20.0, scale) else {
            panic!("the icon is there after the worker said so");
        };
        assert_eq!(picture.width(), icon_pixels(20.0, scale));
    }
    assert_eq!(h.asked(), 3);
}

#[test]
fn an_app_that_cannot_be_found_is_generic_and_never_asked_for() {
    let mut h = harness();
    for app in [
        program("some-app.exe"),
        program(""),
        AppIdentity::Shortcut("relative.lnk".to_owned()),
        AppIdentity::AppId(String::new()),
        AppIdentity::Family("not a family".to_owned()),
    ] {
        assert_eq!(h.icons.resolve(&app, 32.0, 1.0), Tile::Generic, "{app:?}");
    }
    assert_eq!(h.asked(), 0);
}

#[test]
fn release_frees_the_icons_and_a_tile_resolved_before_stays_valid() {
    let mut h = harness();
    let app = program(r"C:\Windows\explorer.exe");
    h.icons.resolve(&app, 32.0, 1.0);
    h.wait();
    let before = h.icons.resolve(&app, 32.0, 1.0);
    assert!(h.icons.kept().1 > 0);
    h.icons.release();
    assert_eq!(h.icons.kept(), (0, 0));
    assert!(matches!(&before, Tile::Icon(picture) if picture.bytes().contains(&255)));
    // Asked for again from the start.
    assert_eq!(h.icons.resolve(&app, 32.0, 1.0), Tile::Generic);
    h.wait();
    assert_eq!(h.icons.resolve(&app, 32.0, 1.0), before);
    assert_eq!(h.asked(), 2);
}

#[test]
fn the_icon_takes_its_share_of_the_tile_in_whole_pixels() {
    for (side, scale) in [(20.0_f32, 1.0_f32), (20.0, 1.5), (32.0, 2.0), (44.0, 1.25)] {
        let pixels = icon_pixels(side, scale) as f32;
        // The nearest size, or the next one where that centres better.
        assert!((pixels - side * tokens::ICON_SHARE * scale).abs() <= 1.0);
    }
    // Never nothing, never more than Windows keeps.
    assert_eq!(icon_pixels(0.0, 1.0), 1);
    assert_eq!(icon_pixels(-5.0, 1.0), 1);
    assert_eq!(icon_pixels(f32::NAN, 1.0), 1);
    assert_eq!(icon_pixels(32.0, f32::NAN), 1);
    assert_eq!(icon_pixels(4000.0, 2.0), tokens::ICON_SIDE_MAX);
}

#[test]
fn a_tile_of_whole_pixels_has_as_much_free_on_one_side_as_on_the_other() {
    for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
        for side in [16.0_f32, 20.0, 24.0, 32.0, 44.0, 64.0] {
            let tile = side * scale;
            if tile.fract() != 0.0 {
                continue;
            }
            let free = tile as u32 - icon_pixels(side, scale);
            assert_eq!(free % 2, 0, "{side} at {scale}");
        }
    }
}

#[test]
fn the_icon_sits_in_the_middle_of_the_tile_on_whole_pixels() {
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        for side in [tokens::BADGE_SIDE, tokens::ROW_SIDE, tokens::LAUNCH_SIDE] {
            let corner = Point::new(37.0, 11.0);
            let area = icon_area(corner, side, scale);
            let pixels = icon_pixels(side, scale) as f32;
            assert!((area.size.width * scale - pixels).abs() < 1e-3);
            assert_eq!(area.size.width, area.size.height);
            for at in [area.origin.x, area.origin.y] {
                assert!(((at * scale).round() - at * scale).abs() < 1e-3);
            }
            // Within half a pixel of the true centre, wherever the tile
            // itself lies on the pixels.
            let half_pixel = 0.5 / scale + 1e-3;
            let middle = area.center();
            assert!((middle.x - (corner.x + side / 2.0)).abs() <= half_pixel);
            assert!((middle.y - (corner.y + side / 2.0)).abs() <= half_pixel);
        }
    }
}

#[test]
fn a_scale_that_makes_no_sense_still_gives_an_area() {
    // Taken as a scale of one.
    let expected = icon_area(Point::new(0.0, 0.0), 20.0, 1.0);
    for scale in [0.0, -2.0, f32::NAN] {
        assert_eq!(icon_area(Point::new(0.0, 0.0), 20.0, scale), expected);
    }
}

#[cfg(feature = "dev")]
mod painted;

#[test]
fn a_scripted_icon_shows_and_an_app_without_one_stays_generic() {
    let scene = FakeIcons::new();
    let (tell, ready) = mpsc::channel();
    let mut icons = AppIcons::new(scene.maker(), move || {
        let _ = tell.send(());
    });
    let [known, other] = [r"C:\Sample\known.exe", r"C:\Sample\other.exe"].map(program);
    let source = Source::of(&known).unwrap();
    scene.put(source.clone(), Picture::new(1, 1, vec![255; 4]).unwrap());
    for app in [&known, &other] {
        assert_eq!(icons.resolve(app, 32.0, 1.0), Tile::Generic);
        ready.recv_timeout(PATIENCE).unwrap();
    }
    assert!(matches!(icons.resolve(&known, 32.0, 1.0), Tile::Icon(_)));
    assert_eq!(icons.resolve(&other, 32.0, 1.0), Tile::Generic);
    let asked = scene.asked();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0].source, source);
}
