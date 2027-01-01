//! The glass look: its colours, and the light on a piece of glass.
//!
//! What lies behind the panel can be anything, a white page as well as a
//! black film. So the tint decides whether text can be read and not the
//! wallpaper: it is dark enough that every pair of text and surface keeps
//! 4.5 to 1 over the lightest backdrop there is. The tests below take the
//! worst of them through it.

use super::Color;
use super::color::{SHELL, WHITE};
use super::palette::{DARK, Palette};

/// What the lower part of the open panel is tinted with. A trace of blue
/// keeps the glass from looking like a grey film over a dark backdrop.
pub const TINT: Color = Color::rgb(6, 7, 10).alpha(0.88);

/// Down to here, in DIPs from the edge of the screen, the shell is as
/// black as the bezel. It is the height of the small notch, which is
/// therefore never glass.
pub const FUSE: f32 = super::shell::SMALL_HEIGHT;
/// The length over which the black below that runs out into the tint.
pub const FADE: f32 = 48.0;

/// The faint shadow on the inside of the lower edge of the panel: how high
/// it reaches, and the tint at the edge itself.
pub const EDGE: f32 = 18.0;
pub const EDGE_TINT: Color = Color::rgb(3, 4, 6).alpha(0.92);

/// How much glass there has to be, in DIPs, before there is a blur behind
/// it. Less is still so dark that nobody sees through it, and the small
/// notch, which swings past its height for a moment, never has one.
pub const BLUR_FROM: f32 = 8.0;
/// How far the blur stays inside the edge of the panel, in DIPs: under the
/// light along that edge, where nobody sees it end. With this much room its
/// round corners fit inside the smoother ones of the panel.
pub const BLUR_INSET: f32 = 1.0;
/// How far ahead of a shrinking panel the blur is cut, as many times as far
/// as the panel moved in the last frame. A panel that sets off goes about
/// two and a half times as far in the frame after.
pub const BLUR_LEAD: f32 = 2.5;

/// The light along the edge of the panel, in DIPs wide: nothing where the
/// panel leaves the bezel, and strongest along the bottom.
pub const SHELL_RIM_WIDTH: f32 = 1.0;
pub const SHELL_RIM: Color = WHITE.alpha(0.2);

/// The grain that keeps the glass from looking like a flat film: the side
/// of the tile it is made of, in pixels, and how opaque its lightest
/// specks are.
pub const GRAIN_TILE: u32 = 64;
pub const GRAIN: f32 = 0.012;

/// The light on a control or a card. A soft glow falls from the top over
/// this share of the height, and never further than this many DIPs.
pub const SHEEN: Color = WHITE.alpha(0.025);
pub const SHEEN_SHARE: f32 = 0.5;
pub const SHEEN_REACH: f32 = 28.0;
/// The shadow along the inside of the lower edge.
pub const SHADE: Color = SHELL.alpha(0.12);
pub const SHADE_SHARE: f32 = 0.3;
pub const SHADE_REACH: f32 = 12.0;
/// The thin bright line around it, as many times as strong as the rim of
/// the palette: at the top, halfway, and at the bottom.
pub const RIM_TOP: f32 = 2.6;
pub const RIM_MIDDLE: f32 = 0.7;
pub const RIM_BOTTOM: f32 = 1.3;

/// The bubble behind an icon: clear glass that lies on black and has to
/// show by its light alone, in the solid look as well. What it is filled
/// with at the top, where the glow from above has run out, and at the
/// bottom.
pub const BUBBLE_FILL: [Color; 3] = [WHITE.alpha(0.24), WHITE.alpha(0.1), WHITE.alpha(0.07)];
pub const BUBBLE_GLOW_ENDS: f32 = 0.5;
/// The shadow inside its lower edge, and where that begins.
pub const BUBBLE_SHADE: Color = SHELL.alpha(0.3);
pub const BUBBLE_SHADE_FROM: f32 = 0.62;
/// The thin line around it: at the top, halfway and at the bottom.
pub const BUBBLE_RIM: [Color; 3] = [WHITE.alpha(0.72), WHITE.alpha(0.16), WHITE.alpha(0.34)];
/// How wide that line is, in DIPs, and never less than a pixel.
pub const BUBBLE_RIM_WIDTH: f32 = 1.0;
/// The line around a bubble in a contrast theme, which has no light.
pub const BUBBLE_LINE: f32 = 1.5;

/// The roles as glass. Only what lies on the glass itself differs from the
/// solid panel: surfaces let the backdrop through, and what is read on
/// them is lighter, since the glass may be lighter than black.
pub const GLASS: Palette = Palette {
    surface: WHITE.alpha(0.035),
    text_secondary: WHITE.alpha(0.76),
    text_tertiary: WHITE.alpha(0.66),
    text_disabled: WHITE.alpha(0.38),
    accent: ACCENT,
    accent_fill_hover: Color::rgb(14, 107, 224),
    on_tint_secondary: WHITE.alpha(0.76),
    fill: WHITE.alpha(0.055),
    fill_hover: WHITE.alpha(0.085),
    fill_pressed: WHITE.alpha(0.105),
    piece: WHITE.alpha(0.105),
    track: WHITE.alpha(0.16),
    rim: WHITE.alpha(0.1),
    focus: ACCENT,
    negative: Color::rgb(255, 170, 164),
    weekend: Color::rgb(248, 174, 170),
    glass: true,
    ..DARK
};

/// The blue of the dark panel, lighter.
const ACCENT: Color = Color::rgb(144, 200, 255);

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: f32 = 4.5;
    const SHAPE: f32 = 3.0;

    /// What may lie behind the panel: the two ends of the scale and every
    /// full colour.
    const BACKDROPS: [Color; 8] = [
        Color::rgb(255, 255, 255),
        Color::rgb(0, 0, 0),
        Color::rgb(255, 0, 0),
        Color::rgb(0, 255, 0),
        Color::rgb(0, 0, 255),
        Color::rgb(255, 255, 0),
        Color::rgb(0, 255, 255),
        Color::rgb(255, 0, 255),
    ];

    /// The most the light on a surface can add to it.
    fn lit(surface: Color) -> Color {
        SHEEN.over(surface)
    }

    /// Everything text lies on, over one backdrop: the panel under its
    /// lightest specks, and a card on it.
    fn grounds(backdrop: Color) -> [Color; 2] {
        let shell = WHITE.alpha(GRAIN).over(TINT.over(backdrop));
        [shell, lit(GLASS.surface.over(shell))]
    }

    fn on_every_ground(check: impl Fn(Color, &str)) {
        for backdrop in BACKDROPS {
            for (ground, name) in grounds(backdrop).into_iter().zip(["shell", "card"]) {
                check(ground, &format!("{name} over {backdrop:?}"));
            }
        }
    }

    fn assert_reads(what: &str, color: Color, surface: Color, place: &str, least: f32) {
        let contrast = color.contrast_on(surface);
        assert!(
            contrast >= least,
            "{what} on {place}: {contrast:.2}, needs {least}"
        );
    }

    #[test]
    fn text_reads_on_any_backdrop() {
        on_every_ground(|ground, place| {
            for (what, color) in [
                ("text", GLASS.text),
                ("secondary", GLASS.text_secondary),
                ("tertiary", GLASS.text_tertiary),
                ("accent", GLASS.accent),
                ("negative", GLASS.negative),
                ("positive", GLASS.positive),
                ("warning", GLASS.warning),
                ("weekend", GLASS.weekend),
            ] {
                assert_reads(what, color, ground, place, TEXT);
            }
        });
    }

    #[test]
    fn text_reads_on_every_state_of_a_control_on_any_backdrop() {
        on_every_ground(|ground, place| {
            for fill in [GLASS.fill, GLASS.fill_hover, GLASS.fill_pressed] {
                let surface = lit(fill.over(ground));
                for (what, color) in [
                    ("label", GLASS.on_fill),
                    ("second line", GLASS.text_secondary),
                    ("accent label", GLASS.accent),
                    ("dangerous label", GLASS.negative),
                    ("weekend", GLASS.weekend),
                ] {
                    assert_reads(what, color, surface, place, TEXT);
                }
            }
            let field = lit(GLASS.fill.over(ground));
            assert_reads("placeholder", GLASS.text_tertiary, field, place, TEXT);
        });
    }

    #[test]
    fn text_reads_on_accent_selection_and_tooltip_on_any_backdrop() {
        for fill in [
            GLASS.accent_fill,
            GLASS.accent_fill_hover,
            GLASS.accent_fill_pressed,
        ] {
            assert_reads("text", GLASS.on_accent, lit(fill), "accent", TEXT);
        }
        // What floats is not glass, so nothing shows through it.
        assert_eq!(GLASS.raised.a, 1.0);
        assert_reads("text", GLASS.text, lit(GLASS.raised), "tooltip", TEXT);
        on_every_ground(|ground, place| {
            let selected = GLASS.selection.over(lit(GLASS.fill.over(ground)));
            assert_reads("selected text", GLASS.on_selection, selected, place, TEXT);
            let row = lit(GLASS.tint.over(ground));
            assert_reads("selected row", GLASS.on_tint, row, place, TEXT);
            assert_reads("its second line", GLASS.on_tint_secondary, row, place, TEXT);
        });
    }

    #[test]
    fn the_shapes_that_carry_state_stand_out_on_any_backdrop() {
        on_every_ground(|ground, place| {
            assert_reads("focus ring", GLASS.focus, ground, place, SHAPE);
            let groove = lit(GLASS.track.over(ground));
            assert_reads("knob", GLASS.knob, groove, place, SHAPE);
            assert_reads("progress", GLASS.accent, groove, place, SHAPE);
        });
    }

    #[test]
    fn the_panel_only_gets_darker_towards_the_bezel_and_the_edge() {
        for backdrop in BACKDROPS {
            let glass = TINT.over(backdrop).luminance();
            for step in 0..=10 {
                let share = step as f32 / 10.0;
                for end in [SHELL, EDGE_TINT] {
                    let mixed = TINT.mix(end, share).over(backdrop).luminance();
                    assert!(mixed <= glass + 1e-6, "{end:?} at {share}");
                }
            }
        }
    }

    #[test]
    fn the_solid_panel_is_not_glass() {
        const { assert!(GLASS.glass && !DARK.glass) };
        // The bezel has one black, in every look.
        assert_eq!(GLASS.shell, DARK.shell);
    }
}
