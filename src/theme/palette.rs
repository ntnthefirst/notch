//! The colours of everything inside the shell, by role.
//!
//! Drawing code never names a colour, only a role. So one set of roles
//! serves the dark panel, and another, made from the colours the user
//! chose in Windows, serves high contrast: no element has to know which
//! one it is drawn with.

use super::Color;
use super::color::{SHELL, WHITE};

/// The blue that marks today, a selection and the focus: light enough to
/// read as text on the dark panel.
const ACCENT: Color = Color::rgb(64, 156, 255);

/// The same blue, deeper, for surfaces that carry white text; a step
/// lighter under the pointer and a step deeper held down.
const ACCENT_FILL: Color = Color::rgb(10, 104, 222);
const ACCENT_FILL_HOVER: Color = Color::rgb(20, 113, 230);
const ACCENT_FILL_PRESSED: Color = Color::rgb(8, 88, 190);

/// A muted red for the weekend: clearly not white, and quieter than the
/// red that says something failed.
const WEEKEND: Color = Color::rgb(222, 112, 108);

/// A colour for every role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The shell itself, behind everything.
    pub shell: Color,
    /// A card when it is drawn solid instead of as glass.
    pub surface: Color,
    /// What floats above the page: a tooltip.
    pub raised: Color,
    /// The outline of what floats.
    pub raised_rim: Color,

    pub text: Color,
    /// Second lines, times, labels beside a value.
    pub text_secondary: Color,
    /// Placeholders and section headers: still readable, never loud.
    pub text_tertiary: Color,
    /// Text of a control that cannot be used.
    pub text_disabled: Color,

    /// Accent as text, icon, ring or bar.
    pub accent: Color,
    /// Accent as a surface under [`Palette::on_accent`]: at rest, under
    /// the pointer, and held down.
    pub accent_fill: Color,
    pub accent_fill_hover: Color,
    pub accent_fill_pressed: Color,
    pub on_accent: Color,
    /// What is selected without being a control of its own: a row, a chip.
    /// Tinted, not filled, with the two kinds of text that lie on it.
    pub tint: Color,
    pub on_tint: Color,
    pub on_tint_secondary: Color,

    /// The surface of a control at rest, under the pointer, and held down.
    pub fill: Color,
    pub fill_hover: Color,
    pub fill_pressed: Color,
    /// Text and icons on a control at rest.
    pub on_fill: Color,
    /// The one colour for text and icons on a control under the pointer or
    /// held down, in a theme where that surface changes colour altogether.
    /// `None` where it only gets lighter and every label keeps its colour.
    pub ink_active: Option<Color>,

    /// The groove of a switch, a slider, a progress bar.
    pub track: Color,
    /// A groove that is only a line, as that of a ring: it has no edge to
    /// draw a rim on, so it has to show by itself.
    pub track_line: Color,
    /// The part of a control that is grabbed and moved.
    pub knob: Color,
    /// A thin line around a control's surface.
    pub rim: Color,
    /// A line that separates two zones.
    pub hairline: Color,
    /// The ring around the control that has the keyboard.
    pub focus: Color,

    /// Behind selected text, and that text itself.
    pub selection: Color,
    pub on_selection: Color,

    /// Status only: done or connected, needs attention, failed.
    pub positive: Color,
    pub warning: Color,
    pub negative: Color,

    /// The dates of Saturday and Sunday in a calendar.
    pub weekend: Color,
    /// How strongly the colours of a picture may light up the shell
    /// around it, from 0 to 1.
    pub glow: f32,
    /// Whether surfaces are pieces of glass: they catch light along their
    /// edges, and what lies behind the panel shimmers through them.
    pub glass: bool,
}

/// The dark panel: white on black, with one blue.
pub const DARK: Palette = Palette {
    shell: SHELL,
    surface: Color::rgb(28, 28, 30),
    raised: Color::rgb(44, 44, 46),
    raised_rim: WHITE.alpha(0.14),
    text: WHITE,
    text_secondary: WHITE.alpha(0.68),
    text_tertiary: WHITE.alpha(0.55),
    text_disabled: WHITE.alpha(0.32),
    accent: ACCENT,
    accent_fill: ACCENT_FILL,
    accent_fill_hover: ACCENT_FILL_HOVER,
    accent_fill_pressed: ACCENT_FILL_PRESSED,
    on_accent: WHITE,
    tint: ACCENT_FILL.alpha(0.36),
    on_tint: WHITE,
    on_tint_secondary: WHITE.alpha(0.68),
    fill: WHITE.alpha(0.09),
    fill_hover: WHITE.alpha(0.14),
    fill_pressed: WHITE.alpha(0.2),
    on_fill: WHITE,
    ink_active: None,
    track: WHITE.alpha(0.2),
    track_line: WHITE.alpha(0.2),
    knob: WHITE,
    rim: WHITE.alpha(0.08),
    hairline: WHITE.alpha(0.12),
    focus: ACCENT,
    selection: ACCENT_FILL.alpha(0.7),
    on_selection: WHITE,
    positive: Color::rgb(50, 215, 75),
    warning: Color::rgb(255, 204, 0),
    negative: Color::rgb(255, 105, 97),
    weekend: WEEKEND,
    glow: 0.4,
    glass: false,
};

/// The colours of the contrast theme the user picked in Windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemColors {
    /// Background, and the text on it.
    pub window: Color,
    pub window_text: Color,
    /// Links.
    pub hotlight: Color,
    /// Text of what cannot be used.
    pub gray_text: Color,
    /// What is selected or under the pointer, and the text on it.
    pub highlight: Color,
    pub highlight_text: Color,
    /// A button, and the text on it.
    pub button_face: Color,
    pub button_text: Color,
}

impl Palette {
    /// The colour of a label on a control that is `active` used, from 0
    /// to 1: `own` where labels keep their colour, and on its way to the
    /// one colour for that surface where they do not.
    pub fn ink(&self, own: Color, active: f32) -> Color {
        match self.ink_active {
            Some(ink) => own.mix(ink, active.clamp(0.0, 1.0)),
            None => own,
        }
    }

    /// The roles filled in from a contrast theme. Every colour is opaque
    /// and is used only on the background its theme pairs it with, so the
    /// contrast the user chose is the contrast they get.
    pub const fn high_contrast(system: &SystemColors) -> Self {
        Self {
            shell: system.window,
            surface: system.window,
            raised: system.window,
            raised_rim: system.window_text,
            text: system.window_text,
            text_secondary: system.window_text,
            text_tertiary: system.window_text,
            text_disabled: system.gray_text,
            accent: system.hotlight,
            accent_fill: system.highlight,
            accent_fill_hover: system.highlight,
            accent_fill_pressed: system.highlight,
            on_accent: system.highlight_text,
            tint: system.highlight,
            on_tint: system.highlight_text,
            on_tint_secondary: system.highlight_text,
            fill: system.button_face,
            fill_hover: system.highlight,
            fill_pressed: system.highlight,
            on_fill: system.button_text,
            ink_active: Some(system.highlight_text),
            track: system.button_face,
            track_line: system.gray_text,
            knob: system.button_text,
            rim: system.button_text,
            hairline: system.window_text,
            focus: system.window_text,
            selection: system.highlight,
            on_selection: system.highlight_text,
            // Status is told by its icon and its words; a contrast theme
            // has no colours to spare for it.
            positive: system.window_text,
            warning: system.window_text,
            negative: system.window_text,
            // A weekend is told by its place in the week.
            weekend: system.window_text,
            // Nothing but the colours of the theme.
            glow: 0.0,
            glass: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What WCAG AA asks of text, and of the shapes that tell controls
    /// apart.
    const TEXT: f32 = 4.5;
    const SHAPE: f32 = 3.0;

    /// The two things text can lie on: the shell, and a solid card.
    const GROUNDS: [Color; 2] = [DARK.shell, DARK.surface];

    fn assert_reads(what: &str, color: Color, ground: Color, least: f32) {
        let contrast = color.contrast_on(ground);
        assert!(
            contrast >= least,
            "{what}: {contrast:.2} on {ground:?}, needs {least}"
        );
    }

    #[test]
    fn text_reads_on_the_shell_and_on_a_solid_card() {
        for ground in GROUNDS {
            assert_reads("text", DARK.text, ground, TEXT);
            assert_reads("secondary", DARK.text_secondary, ground, TEXT);
            assert_reads("tertiary", DARK.text_tertiary, ground, TEXT);
            assert_reads("accent", DARK.accent, ground, TEXT);
            assert_reads("negative", DARK.negative, ground, TEXT);
            assert_reads("positive", DARK.positive, ground, TEXT);
            assert_reads("warning", DARK.warning, ground, TEXT);
            assert_reads("weekend", DARK.weekend, ground, TEXT);
        }
    }

    #[test]
    fn text_reads_on_every_state_of_a_control() {
        for ground in GROUNDS {
            for fill in [DARK.fill, DARK.fill_hover, DARK.fill_pressed] {
                let surface = fill.over(ground);
                assert_reads("label", DARK.on_fill, surface, TEXT);
                assert_reads("second line", DARK.text_secondary, surface, TEXT);
            }
            // A placeholder lies on a field at rest.
            let field = DARK.fill.over(ground);
            assert_reads("placeholder", DARK.text_tertiary, field, TEXT);
        }
    }

    #[test]
    fn text_reads_on_accent_selection_and_tooltip() {
        for fill in [
            DARK.accent_fill,
            DARK.accent_fill_hover,
            DARK.accent_fill_pressed,
        ] {
            assert_reads("on accent", DARK.on_accent, fill, TEXT);
        }
        assert_reads("tooltip", DARK.text, DARK.raised, TEXT);
        for ground in GROUNDS {
            let selected = DARK.selection.over(ground);
            assert_reads("selected text", DARK.on_selection, selected, TEXT);
            let row = DARK.tint.over(ground);
            assert_reads("selected row", DARK.on_tint, row, TEXT);
            assert_reads("its second line", DARK.on_tint_secondary, row, TEXT);
        }
    }

    #[test]
    fn the_shapes_that_carry_state_stand_out() {
        for ground in GROUNDS {
            assert_reads("focus ring", DARK.focus, ground, SHAPE);
            assert_reads("accent surface", DARK.accent_fill, ground, SHAPE);
            assert_reads("knob", DARK.knob, DARK.track.over(ground), SHAPE);
            assert_reads("knob when on", DARK.knob, DARK.accent_fill, SHAPE);
        }
    }

    #[test]
    fn labels_change_colour_only_where_the_theme_says_so() {
        let red = DARK.negative;
        assert_eq!(DARK.ink(red, 1.0), red);
        let theme = Palette {
            ink_active: Some(WHITE),
            ..DARK
        };
        assert_eq!(theme.ink(red, 0.0), red);
        assert_eq!(theme.ink(red, 1.0), WHITE);
        assert_eq!(theme.ink(red, 7.0), WHITE);
    }

    #[test]
    fn a_contrast_theme_keeps_its_pairs_together() {
        let system = SystemColors {
            window: Color::rgb(0, 0, 0),
            window_text: Color::rgb(255, 255, 255),
            hotlight: Color::rgb(128, 128, 255),
            gray_text: Color::rgb(166, 166, 166),
            highlight: Color::rgb(214, 180, 253),
            highlight_text: Color::rgb(43, 43, 43),
            button_face: Color::rgb(0, 0, 0),
            button_text: Color::rgb(255, 255, 255),
        };
        let palette = Palette::high_contrast(&system);
        assert_eq!(
            (palette.shell, palette.text),
            (system.window, system.window_text)
        );
        assert_eq!(
            (palette.fill, palette.on_fill),
            (system.button_face, system.button_text)
        );
        assert_eq!(
            (palette.fill_hover, palette.ink_active),
            (system.highlight, Some(system.highlight_text))
        );
        assert_eq!(
            (palette.tint, palette.on_tint, palette.on_tint_secondary),
            (
                system.highlight,
                system.highlight_text,
                system.highlight_text
            )
        );
        assert_eq!(
            (palette.accent_fill, palette.on_accent),
            (system.highlight, system.highlight_text)
        );
        assert_eq!(
            (palette.selection, palette.on_selection),
            (system.highlight, system.highlight_text)
        );
        assert_eq!(palette.text_disabled, system.gray_text);
        // Nothing translucent: a theme's colours are used as they are.
        for color in [palette.fill, palette.track, palette.hairline, palette.rim] {
            assert_eq!(color.a, 1.0);
        }
    }
}
