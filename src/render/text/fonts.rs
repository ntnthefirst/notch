//! Which fonts are on this machine, and what their letters measure.

use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    IDWriteFactory, IDWriteFontCollection,
};
use windows::core::{Error, HSTRING, Result};

use crate::theme::typography::{
    self as tokens, DISPLAY_CUT_FROM, FAMILY_DISPLAY, FAMILY_FALLBACK, FAMILY_SMALL, FAMILY_TEXT,
    SMALL_CUT_UNTIL, Weight,
};

/// The fonts Windows has installed, and whether the variable interface font
/// is among them.
pub(super) struct Fonts {
    collection: IDWriteFontCollection,
    variable: bool,
}

impl Fonts {
    pub(super) fn new(factory: &IDWriteFactory) -> Result<Self> {
        let mut collection = None;
        // SAFETY: the factory is a live COM object and `collection` is
        // valid for the write. The list is not refreshed: fonts installed
        // while the app runs can wait for its next start.
        unsafe { factory.GetSystemFontCollection(&mut collection, false) }?;
        let collection = collection.ok_or_else(Error::empty)?;
        let has = |family: &str| find(&collection, family).is_some();
        // All three cuts or none: a mix of two families would show.
        let variable = has(FAMILY_SMALL) && has(FAMILY_TEXT) && has(FAMILY_DISPLAY);
        Ok(Self {
            collection,
            variable,
        })
    }

    /// The family a text of `size` DIPs is set in.
    pub(super) fn family(&self, size: f32) -> &'static str {
        family_for(self.variable, size)
    }

    /// Height of the capital letters of `family` in `weight`, as a share of
    /// the font size.
    pub(super) fn cap_height(&self, family: &str, weight: Weight) -> f32 {
        self.measure(family, weight)
            .unwrap_or(tokens::CAP_HEIGHT_FALLBACK)
    }

    fn measure(&self, family: &str, weight: Weight) -> Option<f32> {
        let index = find(&self.collection, family)?;
        let mut metrics = DWRITE_FONT_METRICS::default();
        // SAFETY: the collection is a live COM object, `index` came from
        // it, and `metrics` is valid for the write.
        unsafe {
            let family = self.collection.GetFontFamily(index).ok()?;
            let font = family
                .GetFirstMatchingFont(
                    DWRITE_FONT_WEIGHT(weight.value()),
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                )
                .ok()?;
            font.GetMetrics(&mut metrics);
        }
        let em = f32::from(metrics.designUnitsPerEm);
        let cap = f32::from(metrics.capHeight);
        (em > 0.0 && cap > 0.0).then(|| cap / em)
    }
}

/// Where `family` is in the collection, when it is there.
fn find(collection: &IDWriteFontCollection, family: &str) -> Option<u32> {
    let name = HSTRING::from(family);
    let mut index = 0_u32;
    let mut exists = BOOL::default();
    // SAFETY: the collection is a live COM object, the name is a
    // null-terminated string that outlives the call, and both results are
    // valid for the write.
    unsafe { collection.FindFamilyName(&name, &mut index, &mut exists) }.ok()?;
    exists.as_bool().then_some(index)
}

/// The cut of the variable font for a size, or the one font of Windows 10.
fn family_for(variable: bool, size: f32) -> &'static str {
    if !variable {
        FAMILY_FALLBACK
    } else if size <= SMALL_CUT_UNTIL {
        FAMILY_SMALL
    } else if size < DISPLAY_CUT_FROM {
        FAMILY_TEXT
    } else {
        FAMILY_DISPLAY
    }
}

/// Where the baseline lies below the top of a line of `line` DIPs, so that
/// capital letters of `cap` DIPs stand in its middle. On a whole DIP: the
/// feet of the letters then lie on a pixel edge at 100%.
pub(super) fn baseline(line: f32, cap: f32) -> f32 {
    ((line + cap) / 2.0).round()
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory};

    use super::*;
    use crate::theme::typography::{BODY, CAPTION, DISPLAY, HEADLINE, TITLE};

    #[test]
    fn each_size_gets_the_cut_drawn_for_it() {
        assert_eq!(family_for(true, CAPTION.size), FAMILY_SMALL);
        assert_eq!(family_for(true, BODY.size), FAMILY_TEXT);
        assert_eq!(family_for(true, TITLE.size), FAMILY_TEXT);
        assert_eq!(family_for(true, HEADLINE.size), FAMILY_DISPLAY);
        assert_eq!(family_for(true, DISPLAY.size), FAMILY_DISPLAY);
    }

    #[test]
    fn without_the_variable_font_everything_is_segoe_ui() {
        for style in tokens::SIZES {
            assert_eq!(family_for(false, style.size), FAMILY_FALLBACK);
        }
    }

    #[test]
    fn capitals_stand_in_the_middle_of_their_line() {
        // 20 high with capitals of 10: five above, five below.
        assert_eq!(baseline(20.0, 10.0), 15.0);
        // Never between two pixels.
        assert_eq!(baseline(20.0, 9.8).fract(), 0.0);
    }

    #[test]
    fn the_interface_font_of_this_windows_is_found_and_measured() {
        // SAFETY: the call has no preconditions.
        let factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
        let fonts = Fonts::new(&factory).unwrap();
        // Every Windows since Vista has Segoe UI.
        assert!(find(&fonts.collection, FAMILY_FALLBACK).is_some());
        assert!(find(&fonts.collection, "No Such Font 4f1c").is_none());
        for style in tokens::SIZES {
            let cap = fonts.cap_height(fonts.family(style.size), style.weight);
            assert!((0.6..0.8).contains(&cap), "{cap} for {style:?}");
        }
        assert_eq!(
            fonts.cap_height("No Such Font 4f1c", Weight::Regular),
            tokens::CAP_HEIGHT_FALLBACK
        );
    }
}
