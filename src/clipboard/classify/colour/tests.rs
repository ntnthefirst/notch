use super::*;

fn channels(text: &str) -> Option<(u8, u8, u8, u8)> {
    parse(text).map(|c| (c.red, c.green, c.blue, c.alpha))
}

#[test]
fn hex_colours_of_three_six_and_eight_digits_are_read() {
    assert_eq!(channels("#fff"), Some((255, 255, 255, 255)));
    assert_eq!(channels("#FFF"), Some((255, 255, 255, 255)));
    assert_eq!(channels("#1a2B3c"), Some((26, 43, 60, 255)));
    assert_eq!(channels("#abc"), Some((170, 187, 204, 255)));
    assert_eq!(channels("#11223380"), Some((17, 34, 51, 128)));
    assert_eq!(channels("#00000000"), Some((0, 0, 0, 0)));
    assert_eq!(parse("#fff").map(|c| c.notation), Some(Notation::Hex));
}

#[test]
fn white_space_and_a_closing_semicolon_are_allowed() {
    assert_eq!(channels("  #ff0000\n"), Some((255, 0, 0, 255)));
    assert_eq!(channels("#ff0000;"), Some((255, 0, 0, 255)));
    assert_eq!(channels("rgb(1, 2, 3) ;"), Some((1, 2, 3, 255)));
}

#[test]
fn other_hex_lengths_and_digits_are_not_colours() {
    for text in [
        "#",
        "#f",
        "#ff",
        "#ffff",
        "#fffff",
        "#fffffff",
        "#fffffffff",
        "#gggggg",
        "fff",
        "ff0000",
        "# fff",
        "#fff fff",
        "#fff;;",
        "##fff",
        "#ff-000",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn look_alike_characters_are_not_hex_digits() {
    // Full-width digits, a ligature and Cyrillic letters that look Latin.
    for text in [
        "#\u{ff11}\u{ff12}\u{ff13}",
        "#\u{fb00}f",
        "#\u{430}\u{431}\u{441}",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
    assert_eq!(parse("\u{ff03}fff"), None);
}

#[test]
fn rgb_is_read_in_the_classic_and_the_newer_form() {
    assert_eq!(channels("rgb(255, 0, 0)"), Some((255, 0, 0, 255)));
    assert_eq!(channels("RGB(255,0,0)"), Some((255, 0, 0, 255)));
    assert_eq!(channels("rgb( 12 , 34 , 56 )"), Some((12, 34, 56, 255)));
    assert_eq!(channels("rgb(255 0 0)"), Some((255, 0, 0, 255)));
    assert_eq!(channels("rgb(255 0 0 / 50%)"), Some((255, 0, 0, 128)));
    assert_eq!(channels("rgb(100%, 0%, 50%)"), Some((255, 0, 128, 255)));
    assert_eq!(channels("rgb(254.6, 0.4, 0)"), Some((255, 0, 0, 255)));
    assert_eq!(parse("rgb(1,2,3)").map(|c| c.notation), Some(Notation::Rgb));
}

#[test]
fn rgba_carries_an_alpha_as_a_share_or_a_percentage() {
    assert_eq!(channels("rgba(255, 0, 0, 0.5)"), Some((255, 0, 0, 128)));
    assert_eq!(channels("rgba(0,0,0,0)"), Some((0, 0, 0, 0)));
    assert_eq!(channels("rgba(0, 0, 0, 1)"), Some((0, 0, 0, 255)));
    assert_eq!(channels("rgba(0, 0, 0, 25%)"), Some((0, 0, 0, 64)));
    assert_eq!(channels("rgba(10 20 30 / .5)"), Some((10, 20, 30, 128)));
}

#[test]
fn hsl_is_converted_to_red_green_and_blue() {
    assert_eq!(channels("hsl(0, 100%, 50%)"), Some((255, 0, 0, 255)));
    assert_eq!(channels("hsl(120, 100%, 50%)"), Some((0, 255, 0, 255)));
    assert_eq!(channels("hsl(240deg 100% 50%)"), Some((0, 0, 255, 255)));
    assert_eq!(channels("hsl(60, 100%, 50%)"), Some((255, 255, 0, 255)));
    assert_eq!(channels("hsl(180, 100%, 50%)"), Some((0, 255, 255, 255)));
    assert_eq!(channels("hsl(300, 100%, 50%)"), Some((255, 0, 255, 255)));
    assert_eq!(channels("hsl(210, 50%, 40%)"), Some((51, 102, 153, 255)));
    assert_eq!(channels("hsl(0, 0%, 100%)"), Some((255, 255, 255, 255)));
    assert_eq!(channels("hsl(0, 0%, 0%)"), Some((0, 0, 0, 255)));
    assert_eq!(channels("HSLA(0, 100%, 50%, 0.25)"), Some((255, 0, 0, 64)));
    assert_eq!(
        parse("hsl(0,0%,0%)").map(|c| c.notation),
        Some(Notation::Hsl)
    );
}

#[test]
fn a_hue_wraps_around_the_circle() {
    assert_eq!(channels("hsl(360, 100%, 50%)"), Some((255, 0, 0, 255)));
    assert_eq!(channels("hsl(480, 100%, 50%)"), Some((0, 255, 0, 255)));
    assert_eq!(channels("hsl(-120, 100%, 50%)"), Some((0, 0, 255, 255)));
}

#[test]
fn values_out_of_range_or_malformed_are_not_colours() {
    for text in [
        "rgb(256, 0, 0)",
        "rgb(1, 2)",
        "rgb(1, 2, 3, 4, 5)",
        "rgb(a, b, c)",
        "rgb()",
        "rgb(1,2,3",
        "rgb 1 2 3",
        "rgb(-1, 0, 0)",
        "rgb(1e2, 0, 0)",
        "rgb(inf, 0, 0)",
        "rgb(NaN, 0, 0)",
        "rgb(101%, 0%, 0%)",
        "rgba(0,0,0,2)",
        "rgba(0,0,0,101%)",
        "rgb(1, 2, 3, 0.5 / 0.5)",
        "rgb (1, 2, 3)",
        "color(1, 2, 3)",
        "hsl(0, 100, 50)",
        "hsl(0, 101%, 50%)",
        "hsl(red, 100%, 50%)",
        "hsl(--5, 100%, 50%)",
        "rgb(., 0, 0)",
        "rgb(1.2.3, 0, 0)",
        "rgb(1, 2, 3) and more",
        "red",
        "",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn very_long_text_is_not_looked_at() {
    let long = format!("rgb({}1, 2, 3)", " ".repeat(COLOUR_MAX_LENGTH));
    assert_eq!(parse(&long), None);
}

#[test]
fn an_opaque_colour_is_written_without_alpha() {
    let colour = parse("hsl(0, 100%, 50%)").unwrap();
    assert_eq!(colour.hex(), "#ff0000");
    assert_eq!(colour.rgb(), "rgb(255, 0, 0)");
    assert_eq!(parse("#1A2B3C").unwrap().hex(), "#1a2b3c");
    assert_eq!(parse("#abc").unwrap().rgb(), "rgb(170, 187, 204)");
}

#[test]
fn a_see_through_colour_keeps_its_alpha() {
    let colour = parse("rgba(255, 0, 0, 0.5)").unwrap();
    assert_eq!(colour.hex(), "#ff000080");
    assert_eq!(colour.rgb(), "rgba(255, 0, 0, 0.5)");
    assert_eq!(parse("#00000000").unwrap().rgb(), "rgba(0, 0, 0, 0)");
    assert_eq!(parse("#112233bf").unwrap().rgb(), "rgba(17, 34, 51, 0.75)");
}

#[test]
fn both_notations_read_back_to_the_same_colour() {
    for text in [
        "#000",
        "#fff",
        "#1a2b3c",
        "#11223380",
        "#fedcba01",
        "hsl(33, 44%, 55%)",
    ] {
        let colour = parse(text).unwrap();
        let from_hex = parse(&colour.hex()).unwrap();
        assert_eq!(
            (from_hex.red, from_hex.green, from_hex.blue, from_hex.alpha),
            (colour.red, colour.green, colour.blue, colour.alpha),
            "{text}"
        );
        let from_rgb = parse(&colour.rgb()).unwrap();
        assert_eq!(
            (from_rgb.red, from_rgb.green, from_rgb.blue),
            (colour.red, colour.green, colour.blue),
            "{text}"
        );
    }
}
