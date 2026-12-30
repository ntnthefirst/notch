//! The camera of Windows, read on a thread of its own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use super::{Camera, CameraError, Feed, Notify, mirrored};
use crate::platform::bitmap::Pixels;
use crate::platform::camera::{Capture, Refused};
use crate::platform::com::{Apartment, Threading};
use crate::theme::calls::MIRROR_FRAME_MS;

type Slot = Arc<Mutex<Option<Result<Arc<Pixels>, CameraError>>>>;

/// The camera of this PC.
#[derive(Debug, Default)]
pub struct SystemCamera;

struct SystemFeed {
    slot: Slot,
    stop: Arc<AtomicBool>,
}

fn lock(slot: &Slot) -> MutexGuard<'_, Option<Result<Arc<Pixels>, CameraError>>> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Camera for SystemCamera {
    fn open(&mut self, notify: Notify) -> Result<Box<dyn Feed>, CameraError> {
        let slot = Slot::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (frames, stopped) = (Arc::clone(&slot), Arc::clone(&stop));
        thread::Builder::new()
            .name("camera".to_owned())
            .spawn(move || run(&frames, &stopped, &notify))
            .map_err(|_| CameraError::Failed(0))?;
        Ok(Box::new(SystemFeed { slot, stop }))
    }
}

impl Feed for SystemFeed {
    fn latest(&mut self) -> Option<Result<Arc<Pixels>, CameraError>> {
        lock(&self.slot).take()
    }
}

impl Drop for SystemFeed {
    /// The thread releases the camera within one frame. It is not waited
    /// for: closing a camera can take a moment, and this is the thread of
    /// the window.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn run(slot: &Slot, stop: &AtomicBool, notify: &Notify) {
    if let Err(error) = stream(slot, stop, notify) {
        *lock(slot) = Some(Err(error));
        notify();
    }
}

fn stream(slot: &Slot, stop: &AtomicBool, notify: &Notify) -> Result<(), CameraError> {
    // Declared first, so it outlives the camera.
    let _apartment =
        Apartment::enter(Threading::Multi).map_err(|error| CameraError::Failed(error.code().0))?;
    let capture = Capture::open().map_err(refusal)?;
    while !stop.load(Ordering::Acquire) {
        if let Some(frame) = capture.frame().map_err(refusal)? {
            if let Some(pixels) = mirrored(frame.width, frame.height, &frame.bgra) {
                let unread = lock(slot).replace(Ok(Arc::new(pixels))).is_some();
                // One notice for however many frames nobody took yet.
                if !unread {
                    notify();
                }
            }
        }
        thread::sleep(Duration::from_millis(MIRROR_FRAME_MS));
    }
    Ok(())
}

fn refusal(refused: Refused) -> CameraError {
    match refused {
        Refused::NoCamera => CameraError::NotFound,
        Refused::Denied => CameraError::Denied,
        Refused::Failed(code) => CameraError::Failed(code),
    }
}
