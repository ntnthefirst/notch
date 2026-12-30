//! Taking drops: a window that other programs can drag files and text to.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{E_POINTER, HWND, POINT, POINTL, RPC_E_WRONG_THREAD};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    RegisterDragDrop, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};
use windows::core::{Result, implement};

use super::bound::ThreadBound;
use super::ole::Ole;
use super::read;
use crate::shelf::payload::{Allowed, Feedback, Offer, Payload};

/// A position on the screen in pixels, as Windows reports the pointer
/// during a drag. The window turns it into its own coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

/// What happens to a window during a drag from another program. Only
/// drags of files or text are reported; any other drag is refused
/// without a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropEvent {
    /// A drag came over the window.
    Enter { offer: Offer, at: ScreenPoint },
    /// The pointer moved, or stays where it is: Windows repeats this
    /// while the drag rests over the window.
    Over { at: ScreenPoint },
    /// The drag went elsewhere, was called off, or what it dropped
    /// could not be read.
    Leave,
    /// The drag ended here.
    Drop { payload: Payload, at: ScreenPoint },
}

/// Hears about every [`DropEvent`], on the thread of the window, and
/// answers with what the pointer should show. The answer to a drop is
/// what the program the drag came from is told. Keep it quick: the other
/// program waits for it.
pub type DropHandler = Box<dyn FnMut(DropEvent) -> Feedback>;

/// A window that takes drops, for as long as this value lives.
///
/// Drop it before the window is destroyed. Windows keeps the handler
/// alive through the window, and only a window that still exists can let
/// go of it.
pub struct DropRegistration {
    window: HWND,
    // Declared last, so OLE stays usable until the window is released.
    _ole: Ole,
}

impl DropRegistration {
    /// Lets `window` take drops and sends what happens to `handler`. Call
    /// this on the thread that owns the window. A window can be
    /// registered only once.
    pub fn register(window: HWND, handler: DropHandler) -> Result<Self> {
        let ole = Ole::initialise()?;
        let target = Target::create(handler, Some(window));
        // SAFETY: OLE is initialised on this thread, by `ole` above. An
        // invalid window handle is reported as an error. OLE takes its
        // own reference to the target and lets go of it in
        // RevokeDragDrop.
        unsafe { RegisterDragDrop(window, &target) }?;
        Ok(Self { window, _ole: ole })
    }
}

impl Drop for DropRegistration {
    fn drop(&mut self) {
        // SAFETY: balances the RegisterDragDrop in `register`, on the
        // same thread, as `Ole` makes this type !Send. A window that is
        // gone already is reported as an error, and nothing can be done
        // about it then.
        let _ = unsafe { RevokeDragDrop(self.window) };
    }
}

/// Draws the picture that the program a drag came from gave it, while
/// the drag is over our window.
struct Picture {
    helper: IDropTargetHelper,
    window: HWND,
}

struct State {
    handler: RefCell<DropHandler>,
    /// The drag that is over the window carries something for the panel.
    accepting: Cell<bool>,
    picture: Option<Picture>,
}

#[implement(IDropTarget)]
pub(super) struct Target {
    state: ThreadBound<State>,
}

impl Target {
    /// A drop target that reports to `handler`. With a window it also
    /// shows the picture of the drag over that window.
    pub(super) fn create(handler: DropHandler, window: Option<HWND>) -> IDropTarget {
        let picture = window.and_then(|window| {
            // SAFETY: the class id is a valid GUID. Without COM on this
            // thread the call fails, and the drag simply has no picture.
            let helper =
                unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) };
            Some(Picture {
                helper: helper.ok()?,
                window,
            })
        });
        let state = State {
            handler: RefCell::new(handler),
            accepting: Cell::new(false),
            picture,
        };
        Self {
            state: ThreadBound::new(state),
        }
        .into()
    }
}

impl State {
    fn tell(&self, event: DropEvent) -> Feedback {
        // A handler that lets messages through while it runs could be
        // called again before it returned. That call gets a refusal.
        match self.handler.try_borrow_mut() {
            Ok(mut handler) => handler(event),
            Err(_) => Feedback::None,
        }
    }

    fn entered(&self, data: Option<&IDataObject>, at: ScreenPoint) -> Feedback {
        let offer = data.and_then(read::offer);
        self.accepting.set(offer.is_some());
        offer.map_or(Feedback::None, |offer| {
            self.tell(DropEvent::Enter { offer, at })
        })
    }

    fn moved(&self, at: ScreenPoint) -> Feedback {
        if self.accepting.get() {
            self.tell(DropEvent::Over { at })
        } else {
            Feedback::None
        }
    }

    fn left(&self) {
        if self.accepting.replace(false) {
            self.tell(DropEvent::Leave);
        }
    }

    fn dropped(&self, data: Option<&IDataObject>, at: ScreenPoint) -> Feedback {
        if !self.accepting.replace(false) {
            return Feedback::None;
        }
        match data.and_then(read::payload) {
            Some(payload) => self.tell(DropEvent::Drop { payload, at }),
            None => {
                // The owner saw this drag come in, so it has to hear
                // that it is over.
                self.tell(DropEvent::Leave);
                Feedback::None
            }
        }
    }
}

/// The answer to the other program: `feedback`, or the nearest thing it
/// permits.
fn effect(feedback: Feedback, permitted: DROPEFFECT) -> DROPEFFECT {
    let allowed = Allowed {
        copy: permitted.contains(DROPEFFECT_COPY),
        link: permitted.contains(DROPEFFECT_LINK),
    };
    match feedback.within(allowed) {
        Feedback::None => DROPEFFECT_NONE,
        Feedback::Copy => DROPEFFECT_COPY,
        Feedback::Link => DROPEFFECT_LINK,
    }
}

const fn screen(point: &POINTL) -> ScreenPoint {
    ScreenPoint {
        x: point.x,
        y: point.y,
    }
}

const fn corner(at: ScreenPoint) -> POINT {
    POINT { x: at.x, y: at.y }
}

impl Target_Impl {
    fn state(&self) -> Result<&State> {
        self.state.get().ok_or(RPC_E_WRONG_THREAD.into())
    }
}

/// The place where OLE passes what the other program permits, and where
/// the answer goes.
///
/// # Safety
///
/// `answer` must be null or valid for reads and writes for as long as
/// the reference is used. OLE keeps it valid for the whole call.
unsafe fn slot<'a>(answer: *mut DROPEFFECT) -> Result<&'a mut DROPEFFECT> {
    // SAFETY: the caller promises a pointer that is null or valid.
    unsafe { answer.as_mut() }.ok_or(E_POINTER.into())
}

// The answers of the picture helper are not looked at: a drag without
// its picture still works.
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Option<&IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        answer: *mut DROPEFFECT,
    ) -> Result<()> {
        let state = self.state()?;
        // SAFETY: OLE passes the pointer and keeps it valid for the call.
        let answer = unsafe { slot(answer) }?;
        let at = screen(point);
        *answer = effect(state.entered(data, at), *answer);
        if let (Some(picture), Some(data)) = (&state.picture, data) {
            let (helper, window) = (&picture.helper, picture.window);
            // SAFETY: the helper and the data object are live COM
            // objects, and the point outlives the call.
            let _ = unsafe { helper.DragEnter(window, data, &corner(at), *answer) };
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        answer: *mut DROPEFFECT,
    ) -> Result<()> {
        let state = self.state()?;
        // SAFETY: as in `DragEnter`.
        let answer = unsafe { slot(answer) }?;
        let at = screen(point);
        *answer = effect(state.moved(at), *answer);
        if let Some(picture) = &state.picture {
            // SAFETY: the helper is a live COM object, and the point
            // outlives the call.
            let _ = unsafe { picture.helper.DragOver(&corner(at), *answer) };
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        let state = self.state()?;
        state.left();
        if let Some(picture) = &state.picture {
            // SAFETY: the helper is a live COM object.
            let _ = unsafe { picture.helper.DragLeave() };
        }
        Ok(())
    }

    fn Drop(
        &self,
        data: Option<&IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        answer: *mut DROPEFFECT,
    ) -> Result<()> {
        let state = self.state()?;
        // SAFETY: as in `DragEnter`.
        let answer = unsafe { slot(answer) }?;
        let at = screen(point);
        *answer = effect(state.dropped(data, at), *answer);
        if let (Some(picture), Some(data)) = (&state.picture, data) {
            // SAFETY: as in `DragEnter`.
            let _ = unsafe { picture.helper.Drop(data, &corner(at), *answer) };
        }
        Ok(())
    }
}
