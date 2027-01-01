//! Lays text out and remembers the result.

use std::cell::{Cell, RefCell};

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_RANGE,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_EMERGENCY_BREAK,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteInlineObject,
    IDWriteTextFormat, IDWriteTextLayout, IDWriteTypography,
};
use windows::core::{HSTRING, Result};

use super::cache::{Cache, Setting};
use super::fonts::{self, Fonts};
use super::layout::{Layout, Placed};
use super::{Fit, Lines, TextAlign};
use crate::theme::TextStyle;
use crate::theme::typography::{LAYOUT_CACHE, LOCALE, TEXT_SCALE_MAX, TEXT_SCALE_MIN, Weight};

/// Stands in for "no limit" where DirectWrite wants a number. Far wider
/// than any text the panel shows, and small enough to keep its sums exact.
const UNBOUNDED: f32 = 100_000.0;

/// Ends a text that was cut to a number of lines.
const ELLIPSIS: char = '\u{2026}';

/// Cuts between two characters and puts an ellipsis there.
const TRIM: DWRITE_TRIMMING = DWRITE_TRIMMING {
    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    delimiter: 0,
    delimiterCount: 0,
};

/// One font at one size, and what belongs to it.
struct Format {
    size: u32,
    weight: Weight,
    dwrite: IDWriteTextFormat,
    ellipsis: IDWriteInlineObject,
    /// Height of the capitals, in DIPs.
    cap: f32,
}

/// Turns strings into [`Layout`]s. One per window; it stays on the thread
/// that made it.
pub struct Typesetter {
    factory: IDWriteFactory,
    fonts: Fonts,
    tabular: IDWriteTypography,
    /// The text size setting of Windows, as a factor.
    scale: Cell<f32>,
    formats: RefCell<Vec<Format>>,
    cache: RefCell<Cache<Layout>>,
    /// The text of the layout being made, as DirectWrite reads it. Kept so
    /// that making a layout does not ask for memory each time.
    utf16: RefCell<Vec<u16>>,
}

impl Typesetter {
    pub fn new() -> Result<Self> {
        // SAFETY: the call has no preconditions. The shared factory lets
        // Windows reuse the font data it already holds for other programs.
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }?;
        let fonts = Fonts::new(&factory)?;
        // SAFETY: the factory is a live COM object.
        let tabular = unsafe { factory.CreateTypography() }?;
        let feature = DWRITE_FONT_FEATURE {
            nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
            parameter: 1,
        };
        // SAFETY: the typography is a live COM object and the feature is a
        // plain value.
        unsafe { tabular.AddFontFeature(feature) }?;
        Ok(Self {
            factory,
            fonts,
            tabular,
            scale: Cell::new(TEXT_SCALE_MIN),
            formats: RefCell::new(Vec::new()),
            cache: RefCell::new(Cache::new(LAYOUT_CACHE)),
            utf16: RefCell::new(Vec::new()),
        })
    }

    /// The factor every text is enlarged by.
    pub fn text_scale(&self) -> f32 {
        self.scale.get()
    }

    /// Follows the text size setting of Windows: `factor` is 1.0 for 100%.
    /// Everything laid out before is forgotten when it changes.
    pub fn set_text_scale(&self, factor: f32) {
        let factor = if factor.is_nan() {
            TEXT_SCALE_MIN
        } else {
            factor.clamp(TEXT_SCALE_MIN, TEXT_SCALE_MAX)
        };
        if factor != self.scale.get() {
            self.scale.set(factor);
            self.release();
        }
    }

    /// `style` as it is set under the current text size setting. Line
    /// heights stay on whole DIPs so rows of text keep sharp edges.
    pub fn scaled(&self, style: TextStyle) -> TextStyle {
        let factor = self.scale.get();
        TextStyle {
            size: style.size * factor,
            line: (style.line * factor).round(),
            ..style
        }
    }

    /// Lets go of every layout and font. Called when the panel hides; the
    /// next frame builds what it needs again.
    pub fn release(&self) {
        self.cache.borrow_mut().clear();
        *self.formats.borrow_mut() = Vec::new();
        *self.utf16.borrow_mut() = Vec::new();
    }

    /// How many layouts are being kept.
    pub fn cached(&self) -> usize {
        self.cache.borrow().len()
    }

    /// `text` set in `style`, in the room `fit` gives. The same question
    /// gets the same layout back until [`Typesetter::release`].
    pub fn layout(&self, text: &str, style: TextStyle, fit: Fit) -> Result<Layout> {
        let style = self.scaled(style);
        let setting = Setting::new(&style, &fit);
        if let Some(found) = self.cache.borrow_mut().get(text, &setting) {
            return Ok(found);
        }
        let layout = match fit.lines {
            Lines::AtMost(most) if fit.width.is_finite() => {
                self.clamped(text, &style, &fit, most.max(1) as usize)?
            }
            _ => Layout::new(text, self.place(text, &style, &fit, false)?)?,
        };
        self.cache
            .borrow_mut()
            .insert(text, setting, layout.clone());
        Ok(layout)
    }

    /// `text` wrapped over at most `most` lines. DirectWrite wraps but does
    /// not stop at a number of lines, so when there are more, the text is
    /// cut inside line `most` at the last place where what is left, with
    /// an ellipsis after it, fits.
    fn clamped(&self, text: &str, style: &TextStyle, fit: &Fit, most: usize) -> Result<Layout> {
        let whole = Layout::new(text, self.place(text, style, fit, false)?)?;
        if whole.lines() <= most {
            return Ok(whole);
        }
        let last = whole.line_span(most - 1)?;
        let cuts: Vec<usize> = text[last.clone()]
            .char_indices()
            .map(|(at, _)| last.start + at)
            .collect();
        let shorten = |cut: usize| -> Result<Layout> {
            let mut shown = String::with_capacity(cut + ELLIPSIS.len_utf8());
            shown.push_str(text[..cut].trim_end());
            shown.push(ELLIPSIS);
            Layout::new(&shown, self.place(&shown, style, fit, true)?)
        };
        // Cutting further back never needs more lines, so the cuts that
        // fit all come before the ones that do not.
        let mut best = shorten(last.start)?;
        let (mut low, mut high) = (1, cuts.len());
        while low < high {
            let middle = low + (high - low) / 2;
            let tried = shorten(cuts[middle])?;
            if tried.lines() <= most {
                best = tried;
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        Ok(best)
    }

    /// Has DirectWrite lay `text` out. `style` is already scaled. `cut`
    /// says that the text was shortened before it came here.
    fn place(&self, text: &str, style: &TextStyle, fit: &Fit, cut: bool) -> Result<Placed> {
        let mut formats = self.formats.borrow_mut();
        let format = self.format(&mut formats, style)?;
        let bounded = fit.width.is_finite();
        let width = if bounded {
            fit.width.max(0.0)
        } else {
            UNBOUNDED
        };
        let mut utf16 = self.utf16.borrow_mut();
        utf16.clear();
        utf16.extend(text.encode_utf16());
        if fit.lines == Lines::One {
            // DirectWrite starts a new line at a break even when it may not
            // wrap, and that would be drawn over what comes below.
            for unit in utf16.iter_mut().filter(|unit| is_break(**unit)) {
                *unit = u16::from(b' ');
            }
        }
        // SAFETY: the factory and the format are live COM objects, and the
        // text outlives the call, which copies it.
        let dwrite = unsafe {
            self.factory
                .CreateTextLayout(&utf16, &format.dwrite, width, UNBOUNDED)
        }?;
        let baseline = fonts::baseline(style.line, format.cap);
        let can_trim = bounded && fit.lines == Lines::One;
        // SAFETY: the layout was just made and is not shared yet; every
        // argument is a plain value or a live COM object.
        unsafe {
            dwrite.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, style.line, baseline)?;
            dwrite.SetWordWrapping(match fit.lines {
                Lines::One => DWRITE_WORD_WRAPPING_NO_WRAP,
                // A word longer than the line is broken rather than cut
                // off: Dutch makes long ones.
                Lines::AtMost(_) | Lines::Any => DWRITE_WORD_WRAPPING_EMERGENCY_BREAK,
            })?;
            if can_trim {
                dwrite.SetTrimming(&TRIM, &format.ellipsis)?;
            }
            // In a room without an end there is no middle or far side.
            dwrite.SetTextAlignment(match fit.align {
                TextAlign::Center if bounded => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::End if bounded => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            })?;
        }
        if style.tabular {
            self.set_tabular(&dwrite, utf16.len())?;
        }
        Ok(Placed {
            dwrite,
            line: style.line,
            baseline,
            can_trim,
            cut,
        })
    }

    fn set_tabular(&self, layout: &IDWriteTextLayout, length: usize) -> Result<()> {
        let all = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: u32::try_from(length).unwrap_or(u32::MAX),
        };
        // SAFETY: both are live COM objects; a range past the end of the
        // text is cut to the text.
        unsafe { layout.SetTypography(&self.tabular, all) }
    }

    /// The format for `style`, made when it is asked for the first time.
    fn format<'a>(&self, formats: &'a mut Vec<Format>, style: &TextStyle) -> Result<&'a Format> {
        let size = style.size.to_bits();
        let found = formats
            .iter()
            .position(|format| format.size == size && format.weight == style.weight);
        let index = match found {
            Some(index) => index,
            None => {
                formats.push(self.new_format(style)?);
                formats.len() - 1
            }
        };
        Ok(&formats[index])
    }

    fn new_format(&self, style: &TextStyle) -> Result<Format> {
        let family = self.fonts.family(style.size);
        // SAFETY: the factory is a live COM object and both names are
        // null-terminated strings that outlive the call. With no
        // collection given, the fonts of Windows are used.
        let dwrite = unsafe {
            self.factory.CreateTextFormat(
                &HSTRING::from(family),
                None,
                DWRITE_FONT_WEIGHT(style.weight.value()),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                style.size,
                &HSTRING::from(LOCALE),
            )
        }?;
        // SAFETY: the factory and the format are live COM objects.
        let ellipsis = unsafe { self.factory.CreateEllipsisTrimmingSign(&dwrite) }?;
        Ok(Format {
            size: style.size.to_bits(),
            weight: style.weight,
            dwrite,
            ellipsis,
            cap: self.fonts.cap_height(family, style.weight) * style.size,
        })
    }
}

/// Whether a line ends at this character. Each of them is one unit long.
const fn is_break(unit: u16) -> bool {
    matches!(unit, 0x0A..=0x0D | 0x85 | 0x2028 | 0x2029)
}
