//! The live picture of the window of the call: all of it, fitted into the
//! place the page keeps for it.

use crate::app::media::Seat;
use crate::calls::WindowId;
use crate::live_view::{LiveView, NotShown, Placed, View, on_screen, size_of};
use crate::platform::window::WindowId as PanelId;

#[derive(Default)]
pub(super) struct Live {
    /// The window the port has.
    open: Option<WindowId>,
    placed: Option<Placed>,
    failure: Option<NotShown>,
}

impl Live {
    pub fn failure(&self) -> Option<NotShown> {
        self.failure
    }

    /// Lays the picture of `window` in `seat`, or takes it off the screen
    /// without one. Returns whether the panel has to be drawn again.
    pub fn settle(
        &mut self,
        window: Option<WindowId>,
        seat: Option<Seat>,
        panel: PanelId,
        port: &mut dyn LiveView,
    ) -> bool {
        if self.open.is_some() && self.open != window {
            self.close(port);
        }
        let Some(window) = window else {
            return self.failure.take().is_some();
        };
        let Some(seat) = seat else {
            if self.placed.take().is_some() {
                // Hiding always works.
                let _ = port.place(None);
            }
            return false;
        };
        match self.show(window, seat, panel, port) {
            Ok(changed) => changed,
            Err(why) => {
                // What the layer still shows lies over the sentence.
                let _ = port.place(None);
                self.placed = None;
                self.failure.replace(why) != Some(why)
            }
        }
    }

    fn show(
        &mut self,
        window: WindowId,
        seat: Seat,
        panel: PanelId,
        port: &mut dyn LiveView,
    ) -> Result<bool, NotShown> {
        if self.open.is_none() {
            port.open(panel, window)?;
            self.open = Some(window);
        }
        let source = port.size()?;
        // The frame the page drew was that of the sentence. The picture
        // waits for the next one.
        if self.failure.take().is_some() {
            return Ok(true);
        }
        let placed = View::WHOLE
            .placement(size_of(source), seat.frame)
            .and_then(|placement| on_screen(&placement, seat.panel, seat.scale));
        if placed != self.placed {
            port.place(placed)?;
            self.placed = placed;
        }
        Ok(false)
    }

    pub fn close(&mut self, port: &mut dyn LiveView) {
        if self.open.take().is_some() {
            port.close();
        }
        self.placed = None;
        self.failure = None;
    }
}
