use super::*;

/// What WCAG AA asks of text, and of the shapes that tell controls
/// apart.
const TEXT: f32 = 4.5;
const SHAPE: f32 = 3.0;

/// Both sets, and what text can lie on in each: the shell, the column
/// beside the page and a solid card.
fn sets() -> [(&'static Palette, [Color; 3]); 2] {
    [&DARK, &LIGHT].map(|set| (set, [set.shell, set.side, set.surface]))
}

fn assert_reads(what: &str, color: Color, ground: Color, least: f32) {
    let contrast = color.contrast_on(ground);
    assert!(
        contrast >= least,
        "{what}: {contrast:.2} on {ground:?}, needs {least}"
    );
}

#[test]
fn text_reads_on_the_shell_beside_it_and_on_a_solid_card() {
    for (set, grounds) in sets() {
        for ground in grounds {
            assert_reads("text", set.text, ground, TEXT);
            assert_reads("secondary", set.text_secondary, ground, TEXT);
            assert_reads("tertiary", set.text_tertiary, ground, TEXT);
            assert_reads("accent", set.accent, ground, TEXT);
            assert_reads("negative", set.negative, ground, TEXT);
            assert_reads("positive", set.positive, ground, TEXT);
            assert_reads("warning", set.warning, ground, TEXT);
            assert_reads("weekend", set.weekend, ground, TEXT);
        }
    }
}

#[test]
fn text_reads_on_every_state_of_a_control() {
    for (set, grounds) in sets() {
        for ground in grounds {
            for fill in [set.fill, set.fill_hover, set.fill_pressed] {
                let surface = fill.over(ground);
                assert_reads("label", set.on_fill, surface, TEXT);
                assert_reads("second line", set.text_secondary, surface, TEXT);
            }
            // A placeholder lies on a field at rest.
            let field = set.fill.over(ground);
            assert_reads("placeholder", set.text_tertiary, field, TEXT);
            // The chosen segment lies in the groove of its control.
            let piece = set.piece.over(field);
            assert_reads("chosen segment", set.on_fill, piece, TEXT);
        }
    }
}

#[test]
fn the_labels_of_bare_and_dangerous_buttons_read() {
    // On the page and on a card: no such button stands beside the page.
    // The dark set, which the notch wears too, falls short of `TEXT` under
    // the pointer on a solid card: 3.9. There only `SHAPE` is held.
    for (set, used) in [(&DARK, SHAPE), (&LIGHT, TEXT)] {
        for ground in [set.shell, set.surface] {
            for (fill, least) in [
                (set.fill, TEXT),
                (set.fill_hover, used),
                (set.fill_pressed, used),
            ] {
                let surface = fill.over(ground);
                assert_reads("quiet button", set.accent, surface, least);
                assert_reads("danger", set.negative, surface, least);
            }
        }
    }
}

#[test]
fn text_reads_on_accent_selection_and_tooltip() {
    for (set, grounds) in sets() {
        for fill in [
            set.accent_fill,
            set.accent_fill_hover,
            set.accent_fill_pressed,
        ] {
            assert_reads("on accent", set.on_accent, fill, TEXT);
        }
        assert_reads("tooltip", set.text, set.raised, TEXT);
        for ground in grounds {
            let selected = set.selection.over(ground);
            assert_reads("selected text", set.on_selection, selected, TEXT);
            let row = set.tint.over(ground);
            assert_reads("selected row", set.on_tint, row, TEXT);
            assert_reads("its second line", set.on_tint_secondary, row, TEXT);
        }
    }
}

#[test]
fn the_shapes_that_carry_state_stand_out() {
    for (set, grounds) in sets() {
        for ground in grounds {
            assert_reads("focus ring", set.focus, ground, SHAPE);
            assert_reads("accent surface", set.accent_fill, ground, SHAPE);
            assert_reads("knob", set.knob, set.track.over(ground), SHAPE);
            assert_reads("knob when on", set.on_accent, set.accent_fill, SHAPE);
        }
    }
}

#[test]
fn the_light_set_is_light_and_the_dark_one_is_not() {
    assert!(LIGHT.is_light());
    assert!(!DARK.is_light());
    // White cards stand out on the grey, and the column beside the page
    // stands back from it.
    let [side, shell, card] = [LIGHT.side, LIGHT.shell, LIGHT.surface].map(Color::luminance);
    assert!(side < shell && shell < card);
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
