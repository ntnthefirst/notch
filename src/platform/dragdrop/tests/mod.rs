//! The COM objects of drag and drop, called directly and in this process.
//!
//! No test here starts a drag. A real drag takes hold of the mouse, which
//! belongs to whoever is using the machine. Instead the tests build the
//! data object of a drag and call the methods Windows would call.

mod data;
mod target;
#[cfg(feature = "dev")]
mod window;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, POINTL, RPC_E_CHANGED_MODE, S_OK};
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, DATADIR_GET, FORMATETC, IDataObject,
};
use windows::Win32::System::Ole::{
    CLIPBOARD_FORMAT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropTarget,
};
use windows::Win32::System::SystemServices::MK_LBUTTON;
use windows::core::{IUnknown_Vtbl, Interface};

use super::formats;
use super::memory::Global;
use super::target::{DropEvent, DropHandler, ScreenPoint, Target};
use crate::shelf::payload::Feedback;

/// A clipboard format number that no program uses for anything.
const PRIVATE_FORMAT: CLIPBOARD_FORMAT = CLIPBOARD_FORMAT(0x0321);

/// Everything a program such as Explorer permits a drop to do.
const EVERYTHING: DROPEFFECT =
    DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);

/// How many references are held on a COM object right now.
pub(super) fn references<I: Interface>(object: &I) -> u32 {
    let raw = object.as_raw();
    // SAFETY: every COM object starts with a pointer to a table that
    // begins with the three methods of IUnknown. Taking a reference and
    // giving it straight back leaves the object as it was, and the
    // second call says how many are left.
    unsafe {
        let methods = &**raw.cast::<*const IUnknown_Vtbl>();
        (methods.AddRef)(raw);
        (methods.Release)(raw)
    }
}

/// Whether the thread takes part in COM right now. Joining the other
/// kind of apartment only works on a thread that is in none.
pub(super) fn thread_is_in_com() -> bool {
    // SAFETY: the call has no preconditions, and a success is undone
    // right below.
    let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if joined.is_ok() {
        // SAFETY: balances the successful call above.
        unsafe { CoUninitialize() };
    }
    joined == RPC_E_CHANGED_MODE
}

pub(super) fn files(names: &[&str]) -> Vec<PathBuf> {
    let path = |name: &&str| PathBuf::from(format!("C:\\dragged\\{name}"));
    names.iter().map(path).collect()
}

const fn at(x: i32, y: i32) -> POINTL {
    POINTL { x, y }
}

const fn seen_at(x: i32, y: i32) -> ScreenPoint {
    ScreenPoint { x, y }
}

/// Hands `bytes` to a data object under `format`, the way the shell
/// does: in a block that the data object is told to release.
fn put(data: &IDataObject, format: CLIPBOARD_FORMAT, bytes: &[u8]) {
    let format: FORMATETC = formats::in_memory(format);
    let medium = Global::holding(bytes).unwrap().into_medium();
    // SAFETY: both structures are valid for the call. With `true` the
    // data object takes the medium over, so it is not released here.
    unsafe { data.SetData(&format, &medium, true) }.unwrap();
}

fn put_text(data: &IDataObject, text: &str) {
    put(data, formats::TEXT, &formats::text_bytes(text));
}

/// The formats a data object lists, in its own order.
fn listed(data: &IDataObject) -> Vec<(u16, u32)> {
    // SAFETY: the data object is alive.
    let list = unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) }.unwrap();
    let mut formats = Vec::new();
    loop {
        let mut one = [FORMATETC::default()];
        // SAFETY: the buffer has room for the one format asked for.
        if unsafe { list.Next(&mut one, None) } != S_OK {
            return formats;
        }
        formats.push((one[0].cfFormat, one[0].tymed));
    }
}

// The four calls OLE makes on a drop target during a drag. Each passes
// what the other program permits and gives back the answer of the target.

fn enter(
    target: &IDropTarget,
    data: &IDataObject,
    point: POINTL,
    permitted: DROPEFFECT,
) -> DROPEFFECT {
    let mut effect = permitted;
    // SAFETY: both objects are alive and `effect` is valid for the call.
    unsafe { target.DragEnter(data, MK_LBUTTON, point, &mut effect) }.unwrap();
    effect
}

fn over(target: &IDropTarget, point: POINTL, permitted: DROPEFFECT) -> DROPEFFECT {
    let mut effect = permitted;
    // SAFETY: the target is alive and `effect` is valid for the call.
    unsafe { target.DragOver(MK_LBUTTON, point, &mut effect) }.unwrap();
    effect
}

fn leave(target: &IDropTarget) {
    // SAFETY: the target is alive.
    unsafe { target.DragLeave() }.unwrap();
}

fn let_go(
    target: &IDropTarget,
    data: &IDataObject,
    point: POINTL,
    permitted: DROPEFFECT,
) -> DROPEFFECT {
    let mut effect = permitted;
    // SAFETY: both objects are alive and `effect` is valid for the call.
    unsafe { target.Drop(data, MK_LBUTTON, point, &mut effect) }.unwrap();
    effect
}

/// A drop target for tests: it writes down what it is told and answers
/// with whatever the test set.
struct Recorder {
    events: Rc<RefCell<Vec<DropEvent>>>,
    answer: Rc<Cell<Feedback>>,
}

impl Recorder {
    fn new(answer: Feedback) -> Self {
        Self {
            events: Rc::default(),
            answer: Rc::new(Cell::new(answer)),
        }
    }

    /// A handler that reports to this recorder.
    fn handler(&self) -> DropHandler {
        let (events, answer) = (Rc::clone(&self.events), Rc::clone(&self.answer));
        Box::new(move |event| {
            events.borrow_mut().push(event);
            answer.get()
        })
    }

    /// A drop target that reports to this recorder and belongs to no
    /// window.
    fn target(&self) -> IDropTarget {
        self.target_for(None)
    }

    fn target_for(&self, window: Option<HWND>) -> IDropTarget {
        Target::create(self.handler(), window)
    }

    /// What was reported since the last time this was asked.
    fn take(&self) -> Vec<DropEvent> {
        self.events.take()
    }

    /// Whether a target made from this recorder is still alive
    /// somewhere: its handler holds on to the list of events.
    fn is_held(&self) -> bool {
        Rc::strong_count(&self.events) > 1
    }
}
