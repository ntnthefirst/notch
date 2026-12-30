//! Dragging files out of the panel, to Explorer or any other program.
//!
//! The receiver is permitted to copy the files or to make shortcuts to
//! them, never to move them. With moving left out, Explorer copies by
//! default on every drive, and nothing the panel hands out can make a
//! file leave the place where the user keeps it.

use std::cell::OnceCell;
use std::path::PathBuf;

use windows::Win32::Foundation::{
    BOOL, COLORREF, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, E_INVALIDARG,
    POINT, S_OK, SIZE,
};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, DoDragDrop, IDropSource,
    IDropSource_Impl,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{IDragSourceHelper, SHDRAGIMAGE};
use windows::core::{HRESULT, Result, implement};

use super::data::FileData;
use super::ole::Ole;
use super::picture::Helper;
use crate::platform::bitmap::{Bitmap, Pixels};
use crate::strings::Text;
use crate::theme::shelf::DRAG_IMAGE_MAX_EDGE_PX;

/// What a receiver may do with the files: copy them or link to them.
const PERMITTED: DROPEFFECT = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0);
/// Tells the shell that the picture has no colour that stands for
/// "transparent": its alpha says what shows.
const NO_COLOUR_KEY: COLORREF = COLORREF(0xFFFF_FFFF);

/// How a drag out of the panel ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragEnd {
    /// Dropped; the receiver made copies of the files.
    Copied,
    /// Dropped; the receiver made shortcuts to the files.
    Linked,
    /// Dropped on something that took the files without saying what it
    /// did with them.
    Taken,
    /// Called off with Esc or the other mouse button, or let go where
    /// nothing takes files.
    Cancelled,
    /// The drag could not be carried out.
    Failed,
}

impl DragEnd {
    /// What to tell the user, when there is something to tell.
    pub const fn sentence(self) -> Option<Text> {
        match self {
            Self::Failed => Some(Text::ShelfDragFailed),
            Self::Copied | Self::Linked | Self::Taken | Self::Cancelled => None,
        }
    }

    fn from_outcome(outcome: HRESULT, done: DROPEFFECT) -> Self {
        if outcome == DRAGDROP_S_CANCEL {
            Self::Cancelled
        } else if outcome != DRAGDROP_S_DROP {
            Self::Failed
        } else if done == DROPEFFECT_COPY {
            Self::Copied
        } else if done == DROPEFFECT_LINK {
            Self::Linked
        } else if done == DROPEFFECT_NONE {
            Self::Cancelled
        } else {
            Self::Taken
        }
    }
}

/// What a drag does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Continue,
    Drop,
    Cancel,
}

/// Decides from the keys and buttons, the way Explorer does: Esc or the
/// other mouse button calls the drag off, and letting go of the button
/// that holds the files drops them.
const fn next(escape: bool, left_down: bool, right_down: bool) -> Next {
    if escape || right_down {
        Next::Cancel
    } else if left_down {
        Next::Continue
    } else {
        Next::Drop
    }
}

#[implement(IDropSource)]
struct Source;

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        let left = keys.contains(MK_LBUTTON);
        let right = keys.contains(MK_RBUTTON);
        match next(escape.as_bool(), left, right) {
            Next::Continue => S_OK,
            Next::Drop => DRAGDROP_S_DROP,
            Next::Cancel => DRAGDROP_S_CANCEL,
        }
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        // The standard pointers say exactly what will happen: copy, link
        // or nothing.
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Files, or a text, ready to be dragged out of the panel.
pub struct FileDrag {
    data: IDataObject,
    source: IDropSource,
    /// Kept from the moment there is a picture until the drag is over:
    /// all that time the helper is about this drag.
    helper: OnceCell<Helper<IDragSourceHelper>>,
    // Declared last, so OLE stays usable until the objects above are gone.
    _ole: Ole,
}

impl FileDrag {
    /// Prepares a drag of these files. Fails when none of the paths can
    /// be offered. Call this on the thread that owns the window.
    pub fn new(paths: &[PathBuf]) -> Result<Self> {
        let ole = Ole::initialise()?;
        Ok(Self::carrying(FileData::offering(paths)?, ole))
    }

    /// Prepares a drag of this text, as [`FileDrag::new`] does of files.
    pub fn saying(text: &str) -> Result<Self> {
        let ole = Ole::initialise()?;
        Ok(Self::carrying(FileData::saying(text), ole))
    }

    fn carrying(data: IDataObject, ole: Ole) -> Self {
        Self {
            data,
            source: Source.into(),
            helper: OnceCell::new(),
            _ole: ole,
        }
    }

    /// Lets a picture follow the pointer during the drag, drawn by the
    /// shell. `hold` is the spot of the picture that sits under the
    /// pointer, in pixels from its top-left corner. A drag without a
    /// picture works just the same, and that is what is left when this
    /// fails, as it does while another thread is dragging.
    pub fn set_picture(&self, picture: &Pixels, hold: (u32, u32)) -> Result<()> {
        let sides = 1..=DRAG_IMAGE_MAX_EDGE_PX;
        if !sides.contains(&picture.width()) || !sides.contains(&picture.height()) {
            return Err(E_INVALIDARG.into());
        }
        let helper = Helper::<IDragSourceHelper>::get()?;
        let bitmap = Bitmap::from_pixels(picture)?;
        let image = SHDRAGIMAGE {
            sizeDragImage: SIZE {
                cx: picture.width() as i32,
                cy: picture.height() as i32,
            },
            ptOffset: POINT {
                x: hold.0.min(picture.width()) as i32,
                y: hold.1.min(picture.height()) as i32,
            },
            hbmpDragImage: bitmap.handle(),
            crColorKey: NO_COLOUR_KEY,
        };
        // SAFETY: the description and the bitmap in it are alive for the
        // call, and the data object is a live COM object.
        unsafe { helper.shell().InitializeFromBitmap(&image, &self.data) }?;
        // The shell took the bitmap over and deletes it. After a failure
        // it is still ours and was deleted on the way out above.
        bitmap.release();
        // A second picture finds the first helper still here. Its own is
        // the same object, so nothing is lost with it.
        let _ = self.helper.set(helper);
        Ok(())
    }

    /// The data object of the drag, to see what it carries.
    #[cfg(test)]
    pub(super) const fn data(&self) -> &IDataObject {
        &self.data
    }

    /// Carries out the drag and returns when the files were dropped or
    /// the drag was called off. Call this while the mouse button that
    /// starts the drag is down. Windows runs its own message loop until
    /// the drag ends, so the window stays alive but this call does not
    /// return in the meantime.
    pub fn run(self) -> DragEnd {
        let mut done = DROPEFFECT_NONE;
        // SAFETY: both objects are live COM objects made on this thread,
        // on which OLE is initialised by `_ole`, and `done` is valid for
        // a write for the whole call.
        let outcome = unsafe { DoDragDrop(&self.data, &self.source, PERMITTED, &mut done) };
        DragEnd::from_outcome(outcome, done)
    }
}

// No test here calls `FileDrag::run`: a drag takes hold of the mouse of
// whoever is using the machine. What it decides on the way, and what it
// makes of the outcome, is tested without one.
#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::{E_FAIL, E_UNEXPECTED};
    use windows::Win32::System::Ole::DROPEFFECT_MOVE;

    use super::super::tests::{files, references};
    use super::*;
    use crate::platform::com::thread_is_in_com;
    use crate::shelf::payload::Payload;

    const NO_BUTTONS: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(0);
    const BOTH_BUTTONS: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(MK_LBUTTON.0 | MK_RBUTTON.0);

    #[test]
    fn esc_or_the_other_button_calls_a_drag_off() {
        assert_eq!(next(true, true, false), Next::Cancel);
        assert_eq!(next(true, false, false), Next::Cancel);
        assert_eq!(next(false, true, true), Next::Cancel);
        assert_eq!(next(false, false, true), Next::Cancel);
    }

    #[test]
    fn letting_go_drops_and_holding_on_continues() {
        assert_eq!(next(false, true, false), Next::Continue);
        assert_eq!(next(false, false, false), Next::Drop);
    }

    #[test]
    fn a_text_is_offered_as_text_and_as_nothing_else() {
        let drag = FileDrag::saying("h\u{e9} daar").unwrap();
        let found = crate::platform::dragdrop::read::payload(drag.data()).unwrap();
        assert_eq!(found, Payload::Text("h\u{e9} daar".to_owned()));
    }

    #[test]
    fn the_drop_source_tells_ole_the_same() {
        let source: IDropSource = Source.into();
        // SAFETY: the object is alive, and the calls take plain values.
        unsafe {
            assert_eq!(source.QueryContinueDrag(false, MK_LBUTTON), S_OK);
            assert_eq!(source.QueryContinueDrag(false, NO_BUTTONS), DRAGDROP_S_DROP);
            assert_eq!(
                source.QueryContinueDrag(true, MK_LBUTTON),
                DRAGDROP_S_CANCEL
            );
            assert_eq!(
                source.QueryContinueDrag(false, BOTH_BUTTONS),
                DRAGDROP_S_CANCEL
            );
            for effect in [DROPEFFECT_NONE, DROPEFFECT_COPY, DROPEFFECT_LINK] {
                assert_eq!(source.GiveFeedback(effect), DRAGDROP_S_USEDEFAULTCURSORS);
            }
        }
        assert_eq!(references(&source), 1);
    }

    #[test]
    fn the_end_of_a_drag_is_read_from_what_ole_reports() {
        let end = DragEnd::from_outcome;
        assert_eq!(end(DRAGDROP_S_DROP, DROPEFFECT_COPY), DragEnd::Copied);
        assert_eq!(end(DRAGDROP_S_DROP, DROPEFFECT_LINK), DragEnd::Linked);
        assert_eq!(end(DRAGDROP_S_DROP, DROPEFFECT_NONE), DragEnd::Cancelled);
        assert_eq!(end(DRAGDROP_S_DROP, DROPEFFECT_MOVE), DragEnd::Taken);
        assert_eq!(end(DRAGDROP_S_DROP, PERMITTED), DragEnd::Taken);
        assert_eq!(end(DRAGDROP_S_CANCEL, DROPEFFECT_COPY), DragEnd::Cancelled);
        assert_eq!(end(E_UNEXPECTED, DROPEFFECT_NONE), DragEnd::Failed);
        assert_eq!(end(E_FAIL, DROPEFFECT_COPY), DragEnd::Failed);
    }

    #[test]
    fn only_a_failure_has_something_to_say() {
        assert_eq!(DragEnd::Failed.sentence(), Some(Text::ShelfDragFailed));
        for quiet in [
            DragEnd::Copied,
            DragEnd::Linked,
            DragEnd::Taken,
            DragEnd::Cancelled,
        ] {
            assert_eq!(quiet.sentence(), None);
        }
    }

    #[test]
    fn moving_is_never_permitted() {
        assert!(PERMITTED.contains(DROPEFFECT_COPY));
        assert!(PERMITTED.contains(DROPEFFECT_LINK));
        assert!(!PERMITTED.contains(DROPEFFECT_MOVE));
    }

    #[test]
    fn a_prepared_drag_holds_its_objects_and_lets_go_of_everything() {
        assert!(!thread_is_in_com());
        let drag = FileDrag::new(&files(&["a.png", "b.pdf"])).unwrap();
        assert!(thread_is_in_com());
        assert_eq!(references(drag.data()), 1);
        assert_eq!(references(&drag.source), 1);
        let kept = drag.data().clone();
        drop(drag);
        // Only the pointer taken above is left, and OLE is let go of.
        assert_eq!(references(&kept), 1);
        drop(kept);
        assert!(!thread_is_in_com());
    }

    #[test]
    fn a_drag_of_nothing_usable_is_not_prepared() {
        let relative = [PathBuf::from("relative.txt")];
        let refused = FileDrag::new(&relative).map(drop).unwrap_err();
        assert_eq!(refused.code(), E_INVALIDARG);
        assert!(!thread_is_in_com());
    }

    #[test]
    fn a_picture_that_is_too_large_is_refused_before_the_shell_sees_it() {
        let drag = FileDrag::new(&files(&["a.png"])).unwrap();
        let side = DRAG_IMAGE_MAX_EDGE_PX + 1;
        let wide = Pixels::new(side, 1, vec![0; side as usize * 4]).unwrap();
        let refused = drag.set_picture(&wide, (0, 0)).unwrap_err();
        assert_eq!(refused.code(), E_INVALIDARG);
    }
}
