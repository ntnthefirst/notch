//! Where the pointer is, what its buttons do on the shell, and which
//! pixels are the shell's.

use super::{Command, Controller};
use crate::geometry::Point;
use crate::panel::clock::Tick;
use crate::panel::desk::Desk;
use crate::panel::gesture::Gesture;
use crate::panel::hit;
use crate::platform::message::PointerEvent;
use crate::platform::px::PxPoint;
use crate::reveal::{Event, Zone};

/// Where a finger or a pen touched the panel last. Windows leaves the
/// cursor where it was then, so until the mouse moves this counts as the
/// place of the pointer.
#[derive(Clone, Copy, Debug)]
pub(super) struct Finger {
    at: PxPoint,
    cursor: Option<PxPoint>,
}

impl Controller {
    /// A finger or a pen touched the window at this pixel of the desktop,
    /// or moved over it. What it does is told like what the mouse does.
    pub fn touched(&mut self, desk: &dyn Desk, at: PxPoint) {
        self.finger = Some(Finger {
            at,
            cursor: desk.cursor(),
        });
    }

    /// The pointer did something over the window, at this pixel of it.
    /// With `taken` the press belongs to something on the panel: it does
    /// not put the panel away, and it is no click on the notch.
    pub fn pointer(
        &mut self,
        now: Tick,
        desk: &dyn Desk,
        event: PointerEvent,
        at: PxPoint,
        taken: bool,
    ) -> Vec<Command> {
        let mut out = Vec::new();
        let Some(placement) = self.placement else {
            return out;
        };
        self.watcher.stirred(now.millis());
        let origin = placement.window.origin();
        let on_desktop = PxPoint::new(origin.x.saturating_add(at.x), origin.y.saturating_add(at.y));
        self.point(now, placement.zone(on_desktop), &mut out);
        let spot = placement.to_stage(at);
        match event {
            PointerEvent::Moved => {
                if let Some(Gesture::Drag { up }) = self.gestures.moved(spot).filter(|_| !taken) {
                    self.feed(now, Event::PressDrag { up }, &mut out);
                }
            }
            PointerEvent::Pressed(button) => {
                let shell = self.morph.shape(now.seconds(), placement.centre());
                if hit::on_shell(&shell, spot) {
                    self.gestures.pressed(button, spot);
                }
            }
            PointerEvent::Released(button) => match self.gestures.released(button, spot) {
                Some(Gesture::Click) if !taken => {
                    self.feed(now, Event::Click(self.zone), &mut out);
                }
                Some(Gesture::MiddleClick) => out.push(Command::MiddleClick(spot)),
                _ => {}
            },
        }
        let holding = self.gestures.holding();
        if holding != self.capturing {
            self.capturing = holding;
            out.push(Command::Capture(holding));
        }
        self.sync(now, desk, &mut out);
        out
    }

    /// Windows took the pointer away while a button was down. Returns
    /// whether one was, for all the panel knew: giving the pointer back
    /// after a press sounds the same.
    pub fn capture_lost(&mut self) -> bool {
        self.gestures.cancelled();
        std::mem::take(&mut self.capturing)
    }

    /// Whether a button went down on the shell and is still down.
    pub fn is_held(&self) -> bool {
        self.gestures.holding()
    }

    /// Whether this pixel of the desktop is on the shell as it is drawn,
    /// or on the strip that waits for a drag.
    pub fn on_shell(&self, now: Tick, pixel: PxPoint) -> bool {
        let Some(placement) = self.placement.filter(|_| self.visible) else {
            return false;
        };
        if self.catch.is_some() && placement.edge.contains(pixel) {
            return true;
        }
        let shell = self.morph.shape(now.seconds(), placement.centre());
        hit::on_shell(&shell, placement.to_stage(placement.to_window(pixel)))
    }

    /// A pixel of the window as a point in DIPs, and whether the shell is
    /// there right now.
    pub fn spot(&self, now: Tick, at: PxPoint) -> Option<(Point, bool)> {
        let placement = self.placement?;
        let spot = placement.to_stage(at);
        let shell = self.morph.shape(now.seconds(), placement.centre());
        Some((spot, self.visible && hit::on_shell(&shell, spot)))
    }

    /// Reads the cursor and passes on where it is.
    pub(super) fn look_at(&mut self, now: Tick, desk: &dyn Desk, out: &mut Vec<Command>) {
        let cursor = self.cursor(desk);
        self.watcher.looked(cursor, now.millis());
        let zone = self.zone_of(cursor);
        // A button pressed on the edge itself is a click for whatever lies
        // under it. Only one that was down on the way there carries
        // something.
        self.carried = desk.primary_down() && (zone != Zone::Edge || self.carried);
        self.point(now, zone, out);
    }

    /// Where the pointer is: the cursor, or the finger that was on the
    /// panel after the cursor last moved.
    pub(super) fn cursor(&mut self, desk: &dyn Desk) -> Option<PxPoint> {
        let cursor = desk.cursor();
        self.finger = self.finger.filter(|finger| finger.cursor == cursor);
        self.finger.map(|finger| finger.at).or(cursor)
    }

    pub(super) fn zone_of(&self, cursor: Option<PxPoint>) -> Zone {
        match (self.placement, cursor) {
            (Some(placement), Some(cursor)) => placement.zone(cursor),
            _ => Zone::Away,
        }
    }

    pub(super) fn point(&mut self, now: Tick, zone: Zone, out: &mut Vec<Command>) {
        if zone != self.zone {
            self.zone = zone;
            self.feed(now, Event::Cursor(zone), out);
        }
    }
}
