//! The real drag, through OLE and the pointer of the user.

use std::path::PathBuf;

use super::{Carry, DragEnd, Held};
use crate::platform::dragdrop::FileDrag;

/// Drags on this PC. Making it touches nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemCarry;

impl Carry for SystemCarry {
    fn carry(&self, files: &[PathBuf], held: Option<Held<'_>>) -> DragEnd {
        let Ok(drag) = FileDrag::new(files) else {
            return DragEnd::Failed;
        };
        if let Some(held) = held {
            // A drag without its picture works just the same.
            let _ = drag.set_picture(held.picture, held.hold);
        }
        drag.run()
    }

    fn carry_text(&self, text: &str) -> DragEnd {
        FileDrag::saying(text).map_or(DragEnd::Failed, FileDrag::run)
    }
}
