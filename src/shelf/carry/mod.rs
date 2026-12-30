//! Dragging files out of the panel, to a folder or another program.
//!
//! Windows sits behind [`Carry`]. A test profile gets the fake: a real
//! drag takes hold of the mouse of whoever is using the PC.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemCarry;

use std::path::PathBuf;

use crate::platform::bitmap::Pixels;
pub use crate::platform::dragdrop::DragEnd;

/// The picture that follows the pointer during a drag.
#[derive(Clone, Copy, Debug)]
pub struct Held<'a> {
    pub picture: &'a Pixels,
    /// The spot of the picture that sits under the pointer, in pixels from
    /// its top-left corner.
    pub hold: (u32, u32),
}

/// How the app hands files to whatever is under the mouse.
pub trait Carry {
    /// Drags these files and returns how that ended; a failure has a
    /// sentence, see [`DragEnd::sentence`]. Call it on the thread of the
    /// window, while the mouse button that starts the drag is down. The
    /// window keeps handling its messages in the meantime, so whoever
    /// calls this must not hold on to anything they need.
    fn carry(&self, files: &[PathBuf], held: Option<Held<'_>>) -> DragEnd;

    /// Drags a text, as [`Carry::carry`] drags files.
    fn carry_text(&self, text: &str) -> DragEnd;
}

#[cfg(test)]
mod tests {
    use super::fake::FakeCarry;
    use super::*;
    use crate::strings::Text;

    #[test]
    fn a_drag_ends_the_way_the_script_says() {
        let scene = FakeCarry::new();
        let carry: Box<dyn Carry> = Box::new(scene.clone());
        let files: Vec<PathBuf> = vec![r"C:\Sample\a.txt".into()];
        assert_eq!(carry.carry(&files, None), DragEnd::Cancelled);
        scene.end_with(DragEnd::Copied);
        let picture = Pixels::new(1, 1, vec![0; 4]).unwrap();
        let held = Held {
            picture: &picture,
            hold: (0, 0),
        };
        assert_eq!(carry.carry(&files, Some(held)), DragEnd::Copied);
        scene.end_with(DragEnd::Failed);
        let failed = carry.carry(&[], None);
        assert_eq!(failed.sentence(), Some(Text::ShelfDragFailed));
        assert_eq!(scene.carried(), [files.clone(), files, Vec::new()]);
        assert_eq!(carry.carry_text("een regel"), DragEnd::Failed);
        assert_eq!(scene.said(), ["een regel"]);
    }
}
