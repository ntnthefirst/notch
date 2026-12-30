//! The camera mirror: a look at yourself before a meeting.
//!
//! Windows sits behind [`Camera`]. A test profile gets the fake, so no
//! test ever switches a camera on. The camera runs only for as long as the
//! [`Feed`] it gave lives, and nothing it sees is kept or written.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemCamera;

use std::sync::Arc;

use crate::platform::bitmap::Pixels;
use crate::strings::{Lang, Text};
use crate::theme::calls::MIRROR_WIDTH_MAX;

/// Told when there is a new frame or the camera gave up, on a thread of
/// its own. It must hand that on and return.
pub type Notify = Box<dyn Fn() + Send>;

/// Why there is no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraError {
    NotFound,
    /// Windows does not let the app use the camera.
    Denied,
    /// Holds the code Windows gave.
    Failed(i32),
}

impl CameraError {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        match self {
            Self::NotFound => Text::CameraNotFound.get(lang).to_owned(),
            Self::Denied => Text::CameraDenied.get(lang).to_owned(),
            Self::Failed(code) => Text::CameraFailed.with_code(lang, Some(code)),
        }
    }
}

/// The camera of the PC.
pub trait Camera {
    /// Switches the camera on. Returns at once; the pictures, or why there
    /// are none, come through the feed.
    fn open(&mut self, notify: Notify) -> Result<Box<dyn Feed>, CameraError>;
}

/// A camera that is on. Dropping it releases the camera.
pub trait Feed {
    /// What came in since the last call: the newest picture, or why there
    /// will be no more.
    fn latest(&mut self) -> Option<Result<Arc<Pixels>, CameraError>>;
}

/// A frame of the camera, four bytes per pixel in the order blue, green,
/// red, unused, as a mirror shows it: left and right swapped, opaque, and
/// no larger than the mirror needs. Gives nothing when the bytes do not
/// make a picture of that size.
pub fn mirrored(width: u32, height: u32, bgra: &[u8]) -> Option<Pixels> {
    let (across, down) = (width as usize, height as usize);
    if bgra.len() != across.checked_mul(down)?.checked_mul(4)? {
        return None;
    }
    let step = width.div_ceil(MIRROR_WIDTH_MAX).max(1) as usize;
    let (small_across, small_down) = (across / step, down / step);
    let mut out = Vec::with_capacity(small_across * small_down * 4);
    for row in 0..small_down {
        let line = &bgra[row * step * across * 4..][..across * 4];
        for column in (0..small_across).rev() {
            let at = column * step * 4;
            out.extend_from_slice(&line[at..at + 3]);
            out.push(u8::MAX);
        }
    }
    let size = |side: usize| u32::try_from(side).ok();
    Pixels::new(size(small_across)?, size(small_down)?, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirror_swaps_left_and_right_and_is_opaque() {
        let frame = [1, 2, 3, 0, 4, 5, 6, 0];
        let shown = mirrored(2, 1, &frame).unwrap();
        assert_eq!(
            shown,
            Pixels::new(2, 1, vec![4, 5, 6, 255, 1, 2, 3, 255]).unwrap()
        );
    }

    #[test]
    fn a_large_frame_is_made_smaller() {
        let (width, height) = (MIRROR_WIDTH_MAX * 2, 4);
        let frame = vec![9; (width * height * 4) as usize];
        let shown = mirrored(width, height, &frame).unwrap();
        assert_eq!((shown.width(), shown.height()), (MIRROR_WIDTH_MAX, 2));
    }

    #[test]
    fn bytes_that_are_no_picture_give_nothing() {
        assert!(mirrored(2, 2, &[0; 15]).is_none());
        assert!(mirrored(0, 0, &[]).is_none());
    }

    #[test]
    fn every_failure_has_a_sentence_in_both_languages() {
        for lang in Lang::ALL {
            for error in [CameraError::NotFound, CameraError::Denied] {
                assert!(!error.sentence(lang).is_empty());
            }
            let failed = CameraError::Failed(-2_147_024_891).sentence(lang);
            assert!(failed.ends_with("(0x80070005)"), "{failed}");
        }
    }
}
