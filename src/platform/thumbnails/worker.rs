//! The thread that makes thumbnails, and how it asks the shell for one.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};

use windows::Win32::Foundation::SIZE;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT,
};
use windows::core::HSTRING;

use crate::platform::bitmap::{Bitmap, Pixels};
use crate::platform::com::{Apartment, Threading};

/// Which picture: of which file, and how long its longest side may be,
/// in pixels.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Key {
    pub(super) path: PathBuf,
    pub(super) edge: u32,
}

/// A picture to make. The ticket tells apart two requests for the same
/// picture, of which the first may have been called off.
pub(super) struct Job {
    pub(super) ticket: u64,
    pub(super) key: Key,
}

/// A request that was worked on: its picture, or nothing when none could
/// be made.
pub(super) struct Made {
    pub(super) ticket: u64,
    pub(super) key: Key,
    pub(super) pixels: Option<Pixels>,
}

/// Makes the picture of one file.
pub(super) type Maker = Box<dyn Fn(&Path, u32) -> Option<Pixels> + Send>;
/// Tells the owner that a picture is ready to be collected.
pub(super) type Wake = Box<dyn Fn() + Send>;

/// What the thread does until there is nothing left to ask, or until it
/// is told to stop.
pub(super) fn run(
    jobs: Receiver<Job>,
    made: Sender<Made>,
    stop: Arc<AtomicBool>,
    make: Maker,
    wake: Wake,
) {
    // The shell and the code it runs for a thumbnail expect a thread
    // with an apartment of its own. Without one every request fails,
    // which the owner is told like any other failure.
    let _com = Apartment::enter(Threading::Single);
    stay_out_of_the_way();
    for job in jobs {
        // What was still waiting when the owner closed is not made.
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let pixels = make(&job.key.path, job.key.edge);
        let answer = Made {
            ticket: job.ticket,
            key: job.key,
            pixels,
        };
        if made.send(answer).is_err() {
            break;
        }
        wake();
    }
}

/// A thumbnail is never urgent: whatever the user is doing goes first.
fn stay_out_of_the_way() {
    // SAFETY: the pseudo handle of the current thread is always valid
    // and needs no closing. A refusal leaves the thread at its normal
    // priority, which only costs a little smoothness.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
}

/// The thumbnail Explorer would show for a file, no larger than `edge`
/// pixels on its longest side. For a file without one this is the icon
/// of its kind.
pub(super) fn from_shell(path: &Path, edge: u32) -> Option<Pixels> {
    let side = i32::try_from(edge).ok()?;
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: the name is a null-terminated string that outlives the
    // call, and no bind context is needed for a plain path.
    let found = unsafe { SHCreateItemFromParsingName(&name, None::<&IBindCtx>) };
    let factory: IShellItemImageFactory = found.ok()?;
    let size = SIZE { cx: side, cy: side };
    // SAFETY: the factory is a live COM object. This is the call that
    // can take long.
    let handle = unsafe { factory.GetImage(size, SIIGBF_RESIZETOFIT) }.ok()?;
    // SAFETY: the shell hands the bitmap over to the caller, who has to
    // delete it. It is selected into no device context.
    let bitmap = unsafe { Bitmap::owning(handle) };
    bitmap.to_pixels().ok()
}
