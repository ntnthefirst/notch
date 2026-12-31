//! What an input method is composing, as for Japanese or Chinese. The
//! panel draws that text in its own field, so it reads it here and tells
//! the input method where the caret is, for its list of choices.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, GCS_CURSORPOS,
    GCS_RESULTSTR, HIMC, IME_COMPOSITION_STRING, ImmGetCompositionStringW, ImmGetContext,
    ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionWindow,
};

use super::px::PxRect;
use super::window::WindowId;

/// Longer than anything a person composes at once, in UTF-16 units. A
/// length beyond this is not believed.
const LONGEST: usize = 4096;

/// What there is to know after an input method said that its text changed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Composition {
    /// What it is done with: this text is final.
    pub result: Option<String>,
    /// What it shows so far, and where in it the caret is, in bytes.
    pub shown: Option<(String, Option<usize>)>,
}

/// The input method context of a window, let go of on drop.
struct Lent {
    window: HWND,
    context: HIMC,
}

impl Lent {
    fn of(window: WindowId) -> Option<Self> {
        let window = window.hwnd();
        // SAFETY: the call checks the window itself.
        let context = unsafe { ImmGetContext(window) };
        (!context.is_invalid()).then_some(Self { window, context })
    }

    fn text(&self, what: IME_COMPOSITION_STRING) -> Option<Vec<u16>> {
        // SAFETY: without a buffer the call only tells how many bytes there
        // are.
        let bytes = unsafe { ImmGetCompositionStringW(self.context, what, None, 0) };
        let units = usize::try_from(bytes).ok()? / size_of::<u16>();
        if units > LONGEST {
            return None;
        }
        let mut text = vec![0u16; units];
        if units == 0 {
            return Some(text);
        }
        let room = u32::try_from(units * size_of::<u16>()).ok()?;
        // SAFETY: the buffer has room for as many bytes as the call is
        // told, and lives until after it.
        let written = unsafe {
            ImmGetCompositionStringW(self.context, what, Some(text.as_mut_ptr().cast()), room)
        };
        text.truncate(usize::try_from(written).ok()? / size_of::<u16>());
        Some(text)
    }

    /// Where the caret is in the text it composes, in UTF-16 units.
    fn caret(&self) -> Option<usize> {
        // SAFETY: for the place of the caret the call needs no buffer; the
        // answer is the place itself.
        let at = unsafe { ImmGetCompositionStringW(self.context, GCS_CURSORPOS, None, 0) };
        // The upper half is not part of the answer.
        usize::try_from(at).ok().map(|at| at & 0xFFFF)
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        // SAFETY: the context came from this window and is not used after
        // this.
        let _ = unsafe { ImmReleaseContext(self.window, self.context) };
    }
}

/// Reads what changed. `changed` is what the message of the change said
/// there is to read.
pub fn read(window: WindowId, changed: u32) -> Composition {
    let Some(lent) = Lent::of(window) else {
        return Composition::default();
    };
    let result = (changed & GCS_RESULTSTR.0 != 0)
        .then(|| lent.text(GCS_RESULTSTR))
        .flatten()
        .map(|text| String::from_utf16_lossy(&text));
    let shown = (changed & GCS_COMPSTR.0 != 0)
        .then(|| lent.text(GCS_COMPSTR))
        .flatten()
        .map(|text| {
            let caret = lent.caret().map(|units| bytes_before(&text, units));
            (String::from_utf16_lossy(&text), caret)
        });
    Composition { result, shown }
}

/// How many bytes the first `units` of `text` take as UTF-8.
fn bytes_before(text: &[u16], units: usize) -> usize {
    let before = text.get(..units).unwrap_or(text);
    String::from_utf16_lossy(before).len()
}

/// Has the input method keep its windows beside `caret`, in pixels from
/// the corner of the window.
pub fn place(window: WindowId, caret: PxRect) {
    let Some(lent) = Lent::of(window) else {
        return;
    };
    let area = RECT {
        left: caret.left,
        top: caret.top,
        right: caret.right,
        bottom: caret.bottom,
    };
    let point = POINT {
        x: caret.left,
        y: caret.top,
    };
    let composition = COMPOSITIONFORM {
        dwStyle: CFS_POINT,
        ptCurrentPos: point,
        rcArea: area,
    };
    let candidates = CANDIDATEFORM {
        dwIndex: 0,
        dwStyle: CFS_EXCLUDE,
        ptCurrentPos: point,
        rcArea: area,
    };
    // SAFETY: the context is valid until `lent` is dropped, and both
    // descriptions outlive the calls, which copy them.
    unsafe {
        let _ = ImmSetCompositionWindow(lent.context, &composition);
        let _ = ImmSetCandidateWindow(lent.context, &candidates);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caret_is_counted_in_bytes() {
        let text: Vec<u16> = "aé日\u{1F600}b".encode_utf16().collect();
        assert_eq!(bytes_before(&text, 0), 0);
        assert_eq!(bytes_before(&text, 1), 1);
        assert_eq!(bytes_before(&text, 2), 3);
        assert_eq!(bytes_before(&text, 3), 6);
        assert_eq!(bytes_before(&text, 5), 10);
        assert_eq!(bytes_before(&text, 99), 11);
    }

    #[test]
    fn a_window_that_does_not_exist_has_no_composition() {
        let nowhere = WindowId::from_raw(0);
        assert!(read(nowhere, u32::MAX) == Composition::default());
        place(nowhere, PxRect::new(0, 0, 1, 1));
    }
}
