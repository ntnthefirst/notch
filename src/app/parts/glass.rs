//! What draws the panel on the screen.
//!
//! Not connected: the panel is drawn without glass.

use crate::panel::presenter::{LayeredPresenter, Presenter};
use crate::render::Result;

/// The presenter that suits this PC.
pub fn presenter() -> Result<Box<dyn Presenter>> {
    Ok(Box::new(LayeredPresenter::new()?))
}
