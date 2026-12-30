//! What the controller tells the window to show: the frames of the shell,
//! the strip that catches a drag, and the watching of the cursor that goes
//! with what shows.

use super::{Command, Controller, TimerId};
use crate::geometry::Rect;
use crate::panel::clock::Tick;
use crate::panel::desk::Desk;
use crate::panel::presenter::Frame;
use crate::reveal::{Event, State, Target, Zone};
use crate::theme::panel::{CURSOR_POLL_MS, FRAME_MS};

impl Controller {
    pub(super) fn show(&mut self, now: Tick, target: Target, out: &mut Vec<Command>) {
        self.morph.go(now.seconds(), target, self.pace);
        if target == Target::Hidden {
            out.push(Command::ReturnKeyboard);
        }
        self.step(now, out);
    }

    /// Draws the shell as it is at `now`, and keeps the frame timer running
    /// for exactly as long as the shell still moves.
    pub(super) fn step(&mut self, now: Tick, out: &mut Vec<Command>) {
        let moving = !self.morph.is_settled(now.seconds());
        let shell_gone = !moving && self.reveal.target() == Target::Hidden;
        let gone = shell_gone && self.catch.is_none();
        let frame = self.placement.filter(|_| !gone).map(|placement| Frame {
            origin: placement.window.origin(),
            size: placement.window.size(),
            scale: placement.scale,
            shell: self.morph.shape(now.seconds(), placement.centre()),
            catch: self.catch,
        });
        match frame {
            Some(frame) => {
                self.visible = true;
                out.push(Command::Present(frame));
            }
            None if self.visible => {
                self.visible = false;
                out.push(Command::Hide);
            }
            None => {}
        }
        let animate = moving && frame.is_some();
        if animate != self.animating {
            self.animating = animate;
            out.push(if animate {
                Command::StartTimer(TimerId::Frame, FRAME_MS)
            } else {
                Command::StopTimer(TimerId::Frame)
            });
        }
    }

    /// The strip to keep solid: the edge, while something is carried to it
    /// or dragged over the window. A drag that lost the window on its way
    /// from the edge to a shell that is still growing would count as gone.
    fn wanted_catch(&self, live: bool) -> Option<Rect> {
        let carried_here = self.carried && self.zone == Zone::Edge;
        if live && (self.dragging || carried_here) {
            self.placement
                .and_then(|placement| placement.edge_in_window())
        } else {
            None
        }
    }

    /// Brings the watching of the cursor in line with the state: on unless
    /// the panel is put away where the cursor cannot bring it back. The
    /// same goes for the strip that catches a drag.
    pub(super) fn sync(&mut self, now: Tick, desk: &dyn Desk, out: &mut Vec<Command>) {
        let wanted = self.placement.is_some()
            && !matches!(self.reveal.state(), State::Tucked | State::Suppressed);
        let catch = self.wanted_catch(wanted);
        if catch != self.catch {
            self.catch = catch;
            self.step(now, out);
        }
        let was_off = !self.watcher.polls() && !self.watcher.waits_for_mouse();
        self.watcher.enable(wanted, now.millis());
        if wanted && was_off {
            // Whatever was known about the pointer is out of date, here and
            // in the reveal rules: say where it is, changed or not.
            let cursor = desk.cursor();
            self.watcher.looked(cursor, now.millis());
            self.zone = self.zone_of(cursor);
            self.feed(now, Event::Cursor(self.zone), out);
        }
        let raw = self.listening || self.watcher.waits_for_mouse();
        if raw != self.raw {
            self.raw = raw;
            out.push(Command::ListenRaw(raw));
        }
        let polling = self.watcher.polls();
        if polling != self.polling {
            self.polling = polling;
            out.push(if polling {
                Command::StartTimer(TimerId::Poll, CURSOR_POLL_MS)
            } else {
                Command::StopTimer(TimerId::Poll)
            });
        }
    }
}
