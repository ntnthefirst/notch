use super::*;
use crate::theme::palette::LIGHT;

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

/// Both kinds of glass.
const SETS: [&Palette; 2] = [&GLASS, &GLASS_LIGHT];

/// What the light and the shadow on a surface can make of it.
fn lit(set: &Palette, surface: Color) -> [Color; 2] {
    let glaze = glaze(set);
    [glaze.sheen.over(surface), glaze.shade.over(surface)]
}

/// Everything text lies on, over one backdrop: the panel under its
/// lightest specks and without them, and a card on it.
fn grounds(set: &Palette, backdrop: Color) -> [Color; 3] {
    let shell = glaze(set).tint.over(backdrop);
    let specked = WHITE.alpha(GRAIN).over(shell);
    [
        shell,
        specked,
        glaze(set).sheen.over(set.surface.over(specked)),
    ]
}

fn on_every_ground(check: impl Fn(&Palette, Color, &str)) {
    for set in SETS {
        for backdrop in BACKDROPS {
            let names = ["shell", "specks", "card"];
            for (ground, name) in grounds(set, backdrop).into_iter().zip(names) {
                let light = if set.is_light() { "light" } else { "dark" };
                check(set, ground, &format!("{light} {name} over {backdrop:?}"));
            }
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
    on_every_ground(|set, ground, place| {
        for (what, color) in [
            ("text", set.text),
            ("secondary", set.text_secondary),
            ("tertiary", set.text_tertiary),
            ("accent", set.accent),
            ("negative", set.negative),
            ("positive", set.positive),
            ("warning", set.warning),
            ("weekend", set.weekend),
        ] {
            assert_reads(what, color, ground, place, TEXT);
        }
    });
}

#[test]
fn text_reads_on_every_state_of_a_control_on_any_backdrop() {
    on_every_ground(|set, ground, place| {
        for fill in [set.fill, set.fill_hover, set.fill_pressed] {
            for surface in lit(set, fill.over(ground)) {
                for (what, color) in [
                    ("label", set.on_fill),
                    ("second line", set.text_secondary),
                    ("accent label", set.accent),
                    ("dangerous label", set.negative),
                    ("weekend", set.weekend),
                ] {
                    assert_reads(what, color, surface, place, TEXT);
                }
            }
        }
        for field in lit(set, set.fill.over(ground)) {
            assert_reads("placeholder", set.text_tertiary, field, place, TEXT);
            let piece = set.piece.over(field);
            assert_reads("chosen segment", set.on_fill, piece, place, TEXT);
        }
    });
}

#[test]
fn text_reads_on_accent_selection_and_tooltip_on_any_backdrop() {
    for set in SETS {
        for fill in [
            set.accent_fill,
            set.accent_fill_hover,
            set.accent_fill_pressed,
        ] {
            for surface in lit(set, fill) {
                assert_reads("text", set.on_accent, surface, "accent", TEXT);
            }
        }
        // What floats is not glass, so nothing shows through it.
        assert_eq!(set.raised.a, 1.0);
        for surface in lit(set, set.raised) {
            assert_reads("text", set.text, surface, "tooltip", TEXT);
        }
    }
    on_every_ground(|set, ground, place| {
        for field in lit(set, set.fill.over(ground)) {
            let selected = set.selection.over(field);
            assert_reads("selected text", set.on_selection, selected, place, TEXT);
        }
        for row in lit(set, set.tint.over(ground)) {
            assert_reads("selected row", set.on_tint, row, place, TEXT);
            assert_reads("its second line", set.on_tint_secondary, row, place, TEXT);
        }
    });
}

#[test]
fn the_shapes_that_carry_state_stand_out_on_any_backdrop() {
    on_every_ground(|set, ground, place| {
        assert_reads("focus ring", set.focus, ground, place, SHAPE);
        for groove in lit(set, set.track.over(ground)) {
            assert_reads("knob", set.knob, groove, place, SHAPE);
            assert_reads("progress", set.accent, groove, place, SHAPE);
        }
    });
}

#[test]
fn the_dark_panel_only_gets_darker_towards_the_bezel_and_the_edge() {
    for backdrop in BACKDROPS {
        let glass = DARK_GLAZE.tint.over(backdrop).luminance();
        for step in 0..=10 {
            let share = step as f32 / 10.0;
            for end in [SHELL, DARK_GLAZE.edge_tint] {
                let mixed = DARK_GLAZE.tint.mix(end, share).over(backdrop).luminance();
                assert!(mixed <= glass + 1e-6, "{end:?} at {share}");
            }
        }
    }
}

#[test]
fn the_solid_panel_is_not_glass() {
    const { assert!(GLASS.glass && !DARK.glass) };
    const { assert!(GLASS_LIGHT.glass && !LIGHT.glass) };
    // The small notch looks the same whatever the panel is made of.
    assert_eq!(GLASS.shell, DARK.shell);
    assert_eq!(GLASS_LIGHT.shell, LIGHT.shell);
}
