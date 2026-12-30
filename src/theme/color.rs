//! Colours.

/// A colour with straight (not premultiplied) alpha, components in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }
}

/// True black, so the shell reads as part of the display bezel.
pub const SHELL: Color = Color::rgb(0, 0, 0);

/// Pure white, the colour of text and of light itself on the dark panel.
pub const WHITE: Color = Color::rgb(255, 255, 255);

impl Color {
    /// The same colour, `alpha` opaque.
    pub const fn alpha(self, alpha: f32) -> Self {
        Self { a: alpha, ..self }
    }

    /// The same colour with its opacity multiplied by `factor`, as when a
    /// whole control fades.
    pub fn faded(self, factor: f32) -> Self {
        Self {
            a: self.a * factor.clamp(0.0, 1.0),
            ..self
        }
    }

    /// The colour `t` of the way from this one to `other`, opacity included.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        // Written so that both ends come out exactly.
        let blend = |from: f32, to: f32| from * (1.0 - t) + to * t;
        Self {
            r: blend(self.r, other.r),
            g: blend(self.g, other.g),
            b: blend(self.b, other.b),
            a: blend(self.a, other.a),
        }
    }

    /// What is seen when this colour lies on top of an opaque `backdrop`.
    pub fn over(self, backdrop: Self) -> Self {
        let blend = |top: f32, below: f32| top * self.a + below * (1.0 - self.a);
        Self {
            r: blend(self.r, backdrop.r),
            g: blend(self.g, backdrop.g),
            b: blend(self.b, backdrop.b),
            a: 1.0,
        }
    }

    /// How light the colour is to the eye, from 0 for black to 1 for white,
    /// as WCAG defines it. Opacity is not looked at.
    pub fn luminance(self) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// The contrast between this colour, laid on `backdrop`, and that
    /// backdrop: from 1 for no difference to 21 for black on white. WCAG
    /// asks 4.5 for text and 3 for the outlines of controls.
    pub fn contrast_on(self, backdrop: Self) -> f32 {
        let above = self.over(backdrop).luminance();
        let below = backdrop.luminance();
        (above.max(below) + 0.05) / (above.min(below) + 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_runs_from_one_colour_to_the_other() {
        let black = Color::rgb(0, 0, 0);
        assert_eq!(black.mix(WHITE, 0.0), black);
        assert_eq!(black.mix(WHITE, 1.0), WHITE);
        assert_eq!(black.mix(WHITE, 0.5).r, 0.5);
        assert_eq!(black.mix(WHITE, 7.0), WHITE);
        assert_eq!(black.mix(WHITE, f32::NAN), black);
    }

    #[test]
    fn a_translucent_colour_takes_on_what_lies_below() {
        let seen = WHITE.alpha(0.25).over(Color::rgb(0, 0, 0));
        assert_eq!((seen.r, seen.g, seen.b, seen.a), (0.25, 0.25, 0.25, 1.0));
        assert_eq!(WHITE.over(Color::rgb(9, 9, 9)), WHITE);
    }

    #[test]
    fn fading_multiplies_the_opacity() {
        assert_eq!(WHITE.alpha(0.5).faded(0.5).a, 0.25);
        assert_eq!(WHITE.faded(3.0).a, 1.0);
    }

    #[test]
    fn contrast_follows_wcag() {
        let black = Color::rgb(0, 0, 0);
        assert!((WHITE.contrast_on(black) - 21.0).abs() < 0.01);
        assert!((black.contrast_on(WHITE) - 21.0).abs() < 0.01);
        assert_eq!(black.contrast_on(black), 1.0);
        // The grey that is exactly 4.5 on white, a well-known reference.
        let grey = Color::rgb(118, 118, 118);
        assert!((grey.contrast_on(WHITE) - 4.54).abs() < 0.02);
    }
}
