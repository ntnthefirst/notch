//! Where the panel goes on a monitor. Arithmetic only: a monitor goes in
//! and rectangles come out, so every layout can be tested without a screen.
//!
//! The window never changes size. It covers the open panel plus a margin,
//! and the shell is drawn inside it at whatever size it has at the moment.
//! The parts of the window the shell does not cover are fully transparent.

use crate::geometry::{Point, Rect, Size};
use crate::platform::display::{BASE_DPI, Monitor};
use crate::platform::px::{PxPoint, PxRect, PxSize};
use crate::reveal::Zone;
use crate::shell::ShellGeometry;
use crate::theme::panel::{EDGE_DEPTH, EDGE_WIDTH, STAGE_MARGIN};

/// The area the window covers, in DIPs: the open panel with its shoulders,
/// and room around it for a spring that overshoots.
pub fn stage() -> Size {
    let open = ShellGeometry::open(0.0);
    Size::new(
        open.width + 2.0 * (open.shoulder_reach() + STAGE_MARGIN),
        open.height + STAGE_MARGIN,
    )
}

/// Where everything is on one monitor, in pixels of the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// The window.
    pub window: PxRect,
    /// Pixels per DIP.
    pub scale: f32,
    /// The strip along the top of the screen that the cursor pushes against.
    pub edge: PxRect,
    /// The area of the small notch.
    pub notch: PxRect,
    /// The area of the open panel.
    pub panel: PxRect,
}

impl Placement {
    /// The panel hangs in the middle of the monitor, from the top of the
    /// area the taskbar leaves free: a taskbar docked at the top stays
    /// visible above it. The edge strip is always at the very top of the
    /// screen, the only place where the cursor is stopped.
    pub fn on(monitor: &Monitor) -> Self {
        let scale = scale_of(monitor.dpi);
        let bounds = monitor.bounds;
        let stage = stage();
        let size = PxSize::new(
            even(pixels(stage.width, scale)),
            pixels(stage.height, scale),
        );
        let top = if (bounds.top..bounds.bottom).contains(&monitor.work.top) {
            monitor.work.top
        } else {
            bounds.top
        };
        let window = PxRect::at(PxPoint::new(centred(&bounds, size.width), top), size);
        let edge_size = PxSize::new(
            even(pixels(EDGE_WIDTH, scale)),
            pixels(EDGE_DEPTH, scale).max(1),
        );
        let edge = PxRect::at(
            PxPoint::new(centred(&bounds, edge_size.width), bounds.top),
            edge_size,
        );
        Self {
            window,
            scale,
            edge,
            notch: body_area(&window, scale, &ShellGeometry::small(0.0)),
            panel: body_area(&window, scale, &ShellGeometry::open(0.0)),
        }
    }

    /// Which of the nested areas a pixel of the desktop is in.
    pub fn zone(&self, pixel: PxPoint) -> Zone {
        if self.edge.contains(pixel) {
            Zone::Edge
        } else if self.notch.contains(pixel) {
            Zone::Notch
        } else if self.panel.contains(pixel) {
            Zone::Panel
        } else {
            Zone::Away
        }
    }

    /// The part of the edge strip that the window covers, in DIPs from the
    /// corner of the window. Nothing when a taskbar along the top keeps
    /// the window away from the edge of the screen.
    pub fn edge_in_window(&self) -> Option<Rect> {
        let left = self.edge.left.max(self.window.left);
        let top = self.edge.top.max(self.window.top);
        let right = self.edge.right.min(self.window.right);
        let bottom = self.edge.bottom.min(self.window.bottom);
        if left >= right || top >= bottom {
            return None;
        }
        let dips = |pixels: i32| pixels as f32 / self.scale;
        Some(Rect::new(
            dips(left - self.window.left),
            dips(top - self.window.top),
            dips(right - left),
            dips(bottom - top),
        ))
    }

    /// X of the middle of the window, in DIPs from its left side.
    pub fn centre(&self) -> f32 {
        self.window.width() as f32 / self.scale / 2.0
    }

    /// A pixel of the window, counted from its corner, as a point in DIPs.
    pub fn to_stage(&self, pixel: PxPoint) -> Point {
        // The middle of the pixel, so that the first pixel inside a shape
        // counts as inside it.
        Point::new(
            (pixel.x as f32 + 0.5) / self.scale,
            (pixel.y as f32 + 0.5) / self.scale,
        )
    }

    /// A pixel of the desktop, counted from the corner of the window.
    pub fn to_window(&self, pixel: PxPoint) -> PxPoint {
        PxPoint::new(
            pixel.x.saturating_sub(self.window.left),
            pixel.y.saturating_sub(self.window.top),
        )
    }
}

/// Pixels per DIP at this resolution. A resolution of zero is what Windows
/// reports when it knows nothing, and is taken as no scaling.
fn scale_of(dpi: u32) -> f32 {
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / BASE_DPI as f32
    }
}

/// A length in DIPs as whole pixels, rounded up so nothing is cut off.
fn pixels(dips: f32, scale: f32) -> i32 {
    (dips * scale).ceil() as i32
}

/// An even number of pixels puts the middle of the window between two
/// pixels, which keeps both sides of the shell on whole pixels.
fn even(pixels: i32) -> i32 {
    pixels.saturating_add(pixels.rem_euclid(2))
}

/// The left side that puts `width` pixels in the middle of `bounds`.
fn centred(bounds: &PxRect, width: i32) -> i32 {
    bounds
        .left
        .saturating_add(bounds.width().saturating_sub(width).div_euclid(2))
}

/// The box around a shell that hangs in the middle of `window`.
fn body_area(window: &PxRect, scale: f32, shell: &ShellGeometry) -> PxRect {
    let width = even(pixels(shell.width + 2.0 * shell.shoulder_reach(), scale));
    let size = PxSize::new(width, pixels(shell.height, scale));
    PxRect::at(PxPoint::new(centred(window, width), window.top), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(bounds: PxRect, dpi: u32) -> Monitor {
        Monitor {
            bounds,
            work: bounds,
            dpi,
        }
    }

    #[test]
    fn the_stage_holds_the_open_panel_and_its_margin() {
        assert_eq!(stage(), Size::new(800.0, 224.0));
    }

    #[test]
    fn an_unscaled_monitor_gets_the_panel_in_its_top_middle() {
        let placed = Placement::on(&monitor(PxRect::new(0, 0, 1920, 1080), 96));
        assert_eq!(placed.window, PxRect::new(560, 0, 1360, 224));
        assert_eq!(placed.scale, 1.0);
        assert_eq!(placed.edge, PxRect::new(856, 0, 1064, 2));
        assert_eq!(placed.notch, PxRect::new(844, 0, 1076, 32));
        assert_eq!(placed.panel, PxRect::new(576, 0, 1344, 208));
        assert_eq!(placed.centre(), 400.0);
    }

    #[test]
    fn a_taskbar_at_the_top_stays_visible_above_the_panel() {
        let mut screen = monitor(PxRect::new(0, 0, 1920, 1080), 96);
        screen.work.top = 48;
        let placed = Placement::on(&screen);
        assert_eq!(placed.window, PxRect::new(560, 48, 1360, 272));
        assert_eq!(placed.notch.top, 48);
        // The cursor is still stopped by the top of the screen itself.
        assert_eq!(placed.edge, PxRect::new(856, 0, 1064, 2));
    }

    #[test]
    fn a_taskbar_elsewhere_changes_nothing() {
        let mut screen = monitor(PxRect::new(0, 0, 1920, 1080), 96);
        screen.work = PxRect::new(64, 0, 1920, 1032);
        assert_eq!(
            Placement::on(&screen).window,
            PxRect::new(560, 0, 1360, 224)
        );
    }

    #[test]
    fn a_scaled_monitor_left_of_and_above_the_primary_one() {
        let placed = Placement::on(&monitor(PxRect::new(-2560, -360, 0, 1080), 144));
        assert_eq!(placed.scale, 1.5);
        assert_eq!(placed.window, PxRect::new(-1880, -360, -680, -24));
        assert_eq!(placed.edge, PxRect::new(-1436, -360, -1124, -357));
        assert_eq!(placed.notch, PxRect::new(-1454, -360, -1106, -312));
    }

    #[test]
    fn every_scaling_windows_offers_gives_whole_even_sizes() {
        for (dpi, width, height) in [
            (96, 800, 224),
            (120, 1000, 280),
            (144, 1200, 336),
            (168, 1400, 392),
            (192, 1600, 448),
            (216, 1800, 504),
            (240, 2000, 560),
        ] {
            let placed = Placement::on(&monitor(PxRect::new(0, 0, 3840, 2160), dpi));
            assert_eq!(placed.window.size(), PxSize::new(width, height), "{dpi}");
            assert_eq!(placed.window.left, (3840 - width) / 2, "{dpi}");
        }
    }

    #[test]
    fn an_odd_or_narrow_monitor_still_gets_a_centred_window() {
        let odd = Placement::on(&monitor(PxRect::new(0, 0, 1707, 1067), 96));
        assert_eq!(odd.window, PxRect::new(453, 0, 1253, 224));
        let narrow = Placement::on(&monitor(PxRect::new(100, 0, 740, 480), 96));
        assert_eq!(narrow.window, PxRect::new(20, 0, 820, 224));
    }

    #[test]
    fn nonsense_from_windows_does_not_move_the_panel_off_the_monitor() {
        let mut screen = monitor(PxRect::new(0, 0, 1920, 1080), 0);
        screen.work = PxRect::new(0, 5000, 1920, 6000);
        let placed = Placement::on(&screen);
        assert_eq!(placed.scale, 1.0);
        assert_eq!(placed.window.top, 0);
    }

    #[test]
    fn the_zones_are_nested_from_the_edge_outwards() {
        let placed = Placement::on(&monitor(PxRect::new(0, 0, 1920, 1080), 96));
        assert_eq!(placed.zone(PxPoint::new(960, 0)), Zone::Edge);
        assert_eq!(placed.zone(PxPoint::new(960, 1)), Zone::Edge);
        assert_eq!(placed.zone(PxPoint::new(960, 2)), Zone::Notch);
        // Beside the strip, the top row is still the notch.
        assert_eq!(placed.zone(PxPoint::new(850, 0)), Zone::Notch);
        assert_eq!(placed.zone(PxPoint::new(960, 31)), Zone::Notch);
        assert_eq!(placed.zone(PxPoint::new(960, 32)), Zone::Panel);
        assert_eq!(placed.zone(PxPoint::new(600, 0)), Zone::Panel);
        assert_eq!(placed.zone(PxPoint::new(960, 207)), Zone::Panel);
        assert_eq!(placed.zone(PxPoint::new(960, 208)), Zone::Away);
        assert_eq!(placed.zone(PxPoint::new(100, 0)), Zone::Away);
        assert_eq!(placed.zone(PxPoint::new(960, -1)), Zone::Away);
    }

    #[test]
    fn the_edge_inside_the_window_is_measured_from_its_corner() {
        let wanted = Some(Rect::new(296.0, 0.0, 208.0, 2.0));
        let plain = Placement::on(&monitor(PxRect::new(0, 0, 1920, 1080), 96));
        assert_eq!(plain.edge_in_window(), wanted);
        let scaled = Placement::on(&monitor(PxRect::new(-2560, -360, 0, 1080), 144));
        assert_eq!(scaled.edge_in_window(), wanted);
    }

    #[test]
    fn below_a_taskbar_at_the_top_the_window_has_no_part_of_the_edge() {
        let mut screen = monitor(PxRect::new(0, 0, 1920, 1080), 96);
        screen.work.top = 48;
        assert_eq!(Placement::on(&screen).edge_in_window(), None);
    }

    #[test]
    fn below_a_taskbar_at_the_top_the_edge_and_the_notch_lie_apart() {
        let mut screen = monitor(PxRect::new(0, 0, 1920, 1080), 96);
        screen.work.top = 48;
        let placed = Placement::on(&screen);
        assert_eq!(placed.zone(PxPoint::new(960, 0)), Zone::Edge);
        assert_eq!(placed.zone(PxPoint::new(960, 20)), Zone::Away);
        assert_eq!(placed.zone(PxPoint::new(960, 60)), Zone::Notch);
    }

    #[test]
    fn pixels_of_the_window_become_points_on_the_stage() {
        let placed = Placement::on(&monitor(PxRect::new(-2560, -360, 0, 1080), 144));
        assert_eq!(
            placed.to_window(PxPoint::new(-1880, -360)),
            PxPoint::new(0, 0)
        );
        assert_eq!(
            placed.to_window(PxPoint::new(-1280, -330)),
            PxPoint::new(600, 30)
        );
        assert_eq!(
            placed.to_stage(PxPoint::new(0, 0)),
            Point::new(1.0 / 3.0, 1.0 / 3.0)
        );
        assert_eq!(placed.to_stage(PxPoint::new(600, 29)).x, 600.5 / 1.5);
    }
}
