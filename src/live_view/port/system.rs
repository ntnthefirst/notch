//! The real picture: a thumbnail of the window manager, in a small window
//! right above the panel.

use windows::core::Error;

use super::{LiveView, NotShown, PanelId, Placed, PxRect, PxSize, WindowId};
use crate::platform::live_window::LiveWindow;
use crate::platform::window_facts;

/// Live pictures on this PC. Making it asks nothing.
#[derive(Default)]
pub struct SystemLiveView {
    open: Option<(LiveWindow, WindowId)>,
}

fn failed(error: Error) -> NotShown {
    NotShown::Failed(error.code().0)
}

/// The size of what the program of a window draws, as long as Windows has
/// a picture of it.
fn size_of(source: WindowId) -> Result<PxSize, NotShown> {
    let facts = window_facts::window(source.0).ok_or(NotShown::Gone)?;
    if facts.minimized {
        return Err(NotShown::Minimized);
    }
    let [left, top, right, bottom] = facts.client;
    let size = PxRect::new(left, top, right, bottom).size();
    if facts.visible && size.width > 0 && size.height > 0 {
        Ok(size)
    } else {
        Err(NotShown::Gone)
    }
}

impl LiveView for SystemLiveView {
    fn open(&mut self, panel: PanelId, source: WindowId) -> Result<PxSize, NotShown> {
        self.close();
        let size = size_of(source)?;
        let window = LiveWindow::open(panel, PanelId::from_raw(source.0)).map_err(failed)?;
        self.open = Some((window, source));
        Ok(size)
    }

    fn size(&self) -> Result<PxSize, NotShown> {
        let (_, source) = self.open.as_ref().ok_or(NotShown::Gone)?;
        size_of(*source)
    }

    fn place(&mut self, placed: Option<Placed>) -> Result<(), NotShown> {
        let (window, source) = self.open.as_ref().ok_or(NotShown::Gone)?;
        let Some(placed) = placed else {
            window.hide();
            return Ok(());
        };
        size_of(*source).inspect_err(|_| window.hide())?;
        window.show(placed.part, placed.at).map_err(failed)
    }

    fn another(&self) -> Box<dyn LiveView> {
        Box::new(Self::default())
    }

    fn close(&mut self) {
        self.open = None;
    }
}
